<p align="right"><a href="README.de.md"><img src="docs/screenshots/flag-de.svg" height="22" alt="Deutsch" title="Deutsch"></a>&nbsp;<a href="README.md"><img src="docs/screenshots/flag-gb.svg" height="22" alt="English" title="English"></a></p>

# MicDeck – DJI Mic Mini app for Linux and Windows

**The desktop app for the DJI Mic Mini and Mini 2: one glance tells you whether receiver and mic are on and whether sound is actually reaching your PC.**

<p align="center"><img src="https://img.shields.io/badge/Linux-Fedora%20%7C%20Ubuntu%20%7C%20Mint-3c6eb4" alt="Linux"> <img src="https://img.shields.io/badge/Windows-11-0078d4" alt="Windows 11"> <img src="https://img.shields.io/github/v/release/Hendrik4K/micdeck?label=Version&color=2fd27a" alt="Version"> <img src="https://img.shields.io/badge/Cloud-none-555" alt="Cloud: none"> <img src="https://img.shields.io/badge/License-MIT%20%7C%20Apache--2.0-555" alt="License"></p>

<p align="center"><img src="docs/screenshots/ablauf-en.webp" width="820" alt="MicDeck in short: green means ready, one click mutes, the receiver's gain dial is shown live, safety track switched on and switched off again with one click on the start page"></p>

DJI ships no desktop app for the Mic Mini. MicDeck fills the gap: it reads the receiver over USB, checks in PipeWire whether the sound really arrives, and boils it all down to one traffic light. Green means: start talking, you're good. On top of that you switch noise cancelling, mono/stereo and friends like in DJI's phone app, just on your PC.

> **Unofficial, use at your own risk.** MicDeck is an independent hobby project, not affiliated with DJI or Anthropic. "DJI" and "DJI Mic Mini" only name the device it works with. MicDeck can change settings on the receiver and transmitter. It only sends commands that were tested on real hardware, but it comes without any warranty (see the licenses).

**English and German:** tap a flag in the app to switch, the panel menu follows. By default MicDeck speaks your system's language.

<p align="center"><a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-x86_64.AppImage"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/badges/download-appimage-dark.svg"><img src="docs/badges/download-appimage.svg" height="64" alt="AppImage – no installation needed"></picture></a>&nbsp;<a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-amd64.deb"><img src="docs/badges/download-deb.svg" height="64" alt="Ubuntu · Mint (.deb)"></a>&nbsp;<a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-x86_64.rpm"><img src="docs/badges/download-rpm.svg" height="64" alt="Fedora · openSUSE (.rpm)"></a></p>

<p align="center"><a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-Setup-x64.exe"><img src="docs/badges/download-windows.svg" height="64" alt="Download for Windows 11 – free, no admin rights"></a></p>

> This page describes the current source code, version 26.12.28.7 (year, month, day). The download can be a little older: the version badge above shows what you get.

<details>
<summary><b>🚀 Quick start</b></summary>

**Download, start, done.** Grab the latest version from [Releases](https://github.com/Hendrik4K/micdeck/releases/latest):

| File | For | How |
|---|---|---|
| `MicDeck_…_amd64.AppImage` | any distribution | make it executable (right-click → Properties → Permissions, or `chmod +x`), double-click |
| `MicDeck-….x86_64.rpm` | Fedora, openSUSE | Fedora: `sudo dnf install ./MicDeck-*.rpm`<br>openSUSE: `sudo zypper install --allow-unsigned-rpm ./MicDeck-*.rpm` |
| `MicDeck_…_amd64.deb` | Ubuntu, Linux Mint, Debian | `sudo apt install ./MicDeck_*.deb` |

Then plug in the receiver and start MicDeck. On first start a **Setup** card shows what's still missing, with one button each:

- **USB permission:** lets MicDeck read radio link, battery and settings (asks for your password once; the RPM and DEB bring it along).
- **Default microphone:** makes the DJI Linux's default, so Discord, the browser and friends pick it up.
- **Panel icon** (Cinnamon): adds the MicDeck applet next to the system tray.
- **Start menu** (AppImage): adds MicDeck to the menu, so you don't have to look for the file.

Needs PipeWire (standard on current distributions) and, for all three files, glibc 2.39 or newer (Ubuntu 24.04, Mint 22, Fedora 40, Debian 13, openSUSE Tumbleweed and later). If the AppImage doesn't start on Ubuntu 24.04 or Mint 22, install FUSE 2: `sudo apt install libfuse2t64`.

**Windows 11:** run `MicDeck-Setup-x64.exe`. It checks your PC first, then "Quick setup (recommended)" installs MicDeck for your user only (no admin rights), adds it to the Start menu (so Windows search finds it), puts an icon on your desktop and starts it; "Customize" lets you leave out each of these. Run the same file again to change, repair or remove MicDeck, or remove it under Settings → Apps. Windows SmartScreen may warn because the file is not signed: "More info" → "Run anyway". See [Windows](#windows) for what works there.

**Laid-back kind of person?** Just hand this prompt to your AI agent (Claude Code or Codex on your PC, for example). It checks what's already there and what's missing, and asks you before it changes anything.

```text
Help me set up MicDeck (github.com/Hendrik4K/micdeck) on this Linux PC so I can monitor and configure my DJI Mic Mini from the desktop.
Only check at first and ask me before every change:
1. Which distribution and desktop is this? Is PipeWire with WirePlumber running (`wpctl status`)?
2. Pick the right file from the latest release (github.com/Hendrik4K/micdeck/releases/latest): RPM for Fedora/openSUSE, DEB for Ubuntu/Mint/Debian, otherwise the AppImage. Show me the file and its SHA256 from SHA256SUMS.txt before downloading.
3. Install the package only after my OK (I type the password myself). RPM and DEB include a udev rule that gives only the logged-in user access to the receiver.
4. When I plug in the receiver, check with `lsusb | grep 2ca3` that it is detected and with `wpctl status` that its audio input is there.
5. Start MicDeck and walk me through the Setup card on its first page.
6. Finally, tell me how I can tell that everything is green.
```

**Build it yourself:** Rust 1.90 or newer, Node.js with pnpm, clang and the development packages for WebKitGTK 4.1, librsvg, libxdo and PipeWire (Fedora: `sudo dnf install webkit2gtk4.1-devel librsvg2-devel libxdo-devel pipewire-devel clang rust cargo nodejs`; Ubuntu/Debian: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libpipewire-0.3-dev libspa-0.2-dev libclang-dev clang pkg-config libxdo-dev libssl-dev patchelf file rpm`, Rust via [rustup](https://rustup.rs)), then in the project folder:

```bash
pnpm -C app install
cargo test --workspace
pnpm -C app tauri dev                 # with a real receiver
pnpm -C app tauri dev -- -- --demo    # demo mode without a device
pnpm -C app dev                       # interface only, in the browser at http://127.0.0.1:1420
pnpm -C app tauri build               # AppImage, RPM and DEB in target/release/bundle/
```

Without the `clang` package, libclang doesn't find its own headers (`stdbool.h`) while generating the PipeWire bindings. As a workaround `.cargo/config.toml` points to `/usr/lib/clang/22/include`; adjust the number if your clang version differs.

</details>

<details open>
<summary><b>💡 What it does</b></summary>

- **Traffic light at a glance**<br>Green (ready), yellow (connected, but e.g. muted, no sound or not the default input), red (not connected). Every state comes with a check list and a concrete fix.
- **Panel menu on hover**<br>On Cinnamon, hovering the icon opens a menu: status, live level, mute and the most important switches. A click on the icon opens MicDeck. While a program is recording, the icon pulses.
- **Device settings like DJI's app**<br>Noise cancelling (on/off, basic/strong), mono/stereo, backup recording, low cut, clipping control, auto power-off, power with the camera, transmitter button, transmitter LED. A change only counts once the receiver acknowledges it **and** reports the new value.
- **Live level**<br>In dBFS, with a clipping indicator and loudness in words. A click on a value shows 0 to 100 % instead, also in the card over the taskbar icon. Measured in memory only, while a meter is visible.
- **Big mute button**<br>Flips the mute switch inside the receiver itself, so no program gets sound. If another program lifts the mute, MicDeck warns you. On Windows the button on the side of the microphone does it too: one short press, and a short sound tells you whether you are muted or live again (both can be switched off on the *App* page).
- **Others get quieter while somebody speaks (Windows)**<br>When somebody speaks in Discord, Teams or Zoom, or Claude answers, music, videos and games get quieter and return to their old volume afterwards. You set how far on the *App* page; it is off by default. While [Kopfhörerpegel](https://github.com/Hendrik4K/Kopfhoererpegel) is running, which can do the same, it goes first and MicDeck touches no volume.
- **Microphone test**<br>Just talk: MicDeck records until you pause briefly and plays it back to you. Nothing is stored.
- **Charging-case tricks**<br>Shows "charging" while the transmitter sits in its case. Optional: mute while in the case. And experimental: taking the transmitter out starts dictation in the Claude app, putting it back sends the message.
- **Plug, unplug, replug**<br>All while running, no restart.
- **Device pictures**<br>MicDeck ships pictures of the receiver and transmitter (AI-generated, without logos). Switch on "Upload your own pictures" on the *App* page, rest the pointer on a device for about 5 seconds until the ring closes, click "Upload PNG" and drop in your own photo. "Default" brings the built-in picture back. In the built-in picture the receiver's dial turns along, the value it is set to turns orange (over your own picture it is shown as a label), and the lamps show what is lit on the receiver: green when linked, yellow with noise reduction, blinking green without a microphone; the glow at the top edge stands for mono (green) or stereo (cyan).

<ins>Why it exists:</ins> DJI ships no Linux app, and the existing community tools ([DJI-Mic-Control](https://github.com/ShadowBitBasher/DJI-Mic-Control), [dji-mic-mo](https://github.com/usokawa/dji-mic-mo)) talk to the receiver but don't check the part that usually goes wrong on Linux: whether the sound really reaches PipeWire.

</details>

<details>
<summary><b>📷 More pictures</b></summary>

<p align="center"><img src="docs/screenshots/ablauf-panel.webp" width="820" alt="Pointer hovers the MicDeck panel icon, menu with live level, click opens MicDeck, noise cancelling switched on, settings opened"></p>

<p align="center"><img src="docs/screenshots/ablauf-bild.webp" width="820" alt="Pointer rests on the receiver for 5 seconds: the ring closes, Upload PNG puts in your own picture, Default brings the built-in one back"></p>

| Device settings | Diagnostics |
|---|---|
| ![Device settings](docs/screenshots/device.png) | ![Diagnostics](docs/screenshots/diagnose.png) |
| **Receiver on, no transmitter** | **Not connected** |
| ![No transmitter](docs/screenshots/no-transmitter.png) | ![Not connected](docs/screenshots/unplugged.png) |

*All pictures and animations show demo data from the browser preview, no real measurements. Desktop and panel in the animation with the panel icon are staged, and it still shows an older version.*

</details>

<details>
<summary><b>🧰 Requirements</b></summary>

**Tested:** DJI Mic Mini 2 (MicDeck calls it "DJI Mic Mini", Windows "DJI Mic 3 (Wireless Mic Rx)"; receiver USB `2ca3:4011`, firmware 02.03.17.00 and earlier 01.01.00.56), one transmitter, Fedora 44 with Cinnamon on X11, PipeWire 1.6, WirePlumber 0.5; Windows 11 25H2.

**Not tested:** DJI Mic Mini 2S, two transmitters at once, Wayland, other desktops, the AppImage and DEB on other distributions. Reports and fixes are welcome.

**USB access:** sound and level work without it. To read the receiver's status data (transmitters connected, battery, settings) MicDeck needs access to this one USB device. The RPM and DEB install `packaging/70-micdeck.rules` (with the AppImage, the Setup card does it), which grants it only to the user logged in at the computer (`uaccess`): no `0666`, no extra group. By hand:

```bash
sudo install -m 0644 packaging/70-micdeck.rules /etc/udev/rules.d/70-micdeck.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=2ca3
```

**For charging-case dictation:** X11, the Claude desktop app and its dictation shortcut left at the default **Ctrl+D**.

</details>

<details>
<summary><b>🎛️ Using it in detail</b></summary>

- **Pages:** *MicDeck* (device stage, audio monitor with mute button and microphone test, quick settings), *Settings*, *Diagnostics* and *App*. `micdeck --page=device` opens a page directly (`overview`, `device`, `diagnose`, `app`).
- **Panel:** with the Cinnamon applet, hovering opens the menu; a click on the icon, the picture or the gear opens MicDeck. Without the applet there is a regular panel icon with a right-click menu. Closing the window hides MicDeck in the panel.
- **What MicDeck never sends:** the plug-free external speaker (restarts the receiver, change it in DJI's app), voice tone (Mic Mini 2 only), gain (dial only, shown read-only), firmware updates (DJI's app only). The same rules as in DJI's app apply: backup recording only in mono, basic/strong only with noise cancelling on, transmitter settings only with a transmitter switched on. With a single transmitter MicDeck stays in mono.
- **Device log:** every step of a change is listed for 30 minutes under *Diagnostics* and in `~/.local/state/micdeck/device-writes.log`.
- **Your own device pictures:** rest the pointer on a device for 5 seconds and choose "Upload PNG" (WebP or JPEG work too, ideally cut out, at most 10 MB). MicDeck copies the picture into `~/.config/micdeck/devices/`, so the original can go. The previous picture stays there as `receiver-vorher.png` or `transmitter-vorher.png`. By hand: put `receiver.png` and `transmitter.png` into that folder and restart MicDeck. An optional `leds.json` in the same folder places the status lights, in percent of each picture:
  `{"receiver": {"power": [25, 56], "unit1": [13, 24], "unit2": [22, 27]}, "transmitter": {"status": [76, 56]}}`
- **Mute while in the case:** transmitter 1 into the case mutes, taking it out unmutes. If a program (a browser, say) starts recording meanwhile, MicDeck lifts the mute just for that and mutes again 2 s after it ends. A mute you set yourself is never lifted.
- **Tray icon on Windows:** it shivers for a moment when the microphone is muted or live again, while the new colour runs once around its ring. With Windows' "Animation effects" turned off, it only changes colour.
- **Side button on Windows:** Windows takes a press for the "volume up" key. While muting with the side button is on and the receiver is plugged in, MicDeck looks at that one key and swallows it when the receiver reports a press at the same moment, so neither the volume nor the volume display reacts. Volume keys of keyboards and headphones keep working. Of all other keys only the number is compared, nothing is stored.
- **Charging-case dictation (experimental):** taking transmitter 1 out brings the Claude window to the front and presses Ctrl+D. Putting it back waits 1 s for the end of your sentence, presses Ctrl+D, waits 2 s for the text and sends it with Enter. Keys only ever go to the Claude window; if it can't be brought to the front, nothing happens.
- **Language:** the flags on the *Settings* page (next to the device name) and on the *App* page switch between German and English; the choice is saved, without it MicDeck follows the system language.
- **Start at login** creates `~/.config/autostart/micdeck.desktop` (panel only) and removes it when switched off. Settings live in `~/.config/micdeck/settings.json`.
- **Demo mode:** `micdeck --demo` cycles through all twelve scenarios, `micdeck --demo=no-transmitter` shows one.
- **Debugging:** `RUST_LOG=info,usb_link=debug,audio_pw=debug micdeck`; `usb_link=trace` also prints every status frame from the receiver as hex.

</details>

<details>
<summary><b>🗑️ Uninstall</b></summary>

First take the icon off the panel (right-click → Remove), then:

- **RPM or DEB:** the package is called `mic-deck`. `sudo dnf remove mic-deck` (Fedora), `sudo zypper remove mic-deck` (openSUSE) or `sudo apt remove mic-deck` (Ubuntu, Mint, Debian). This also removes the udev rule and the panel applet.
- **AppImage:** delete the file and what the Setup card created:

```bash
rm -f ~/.local/share/applications/micdeck.desktop ~/.local/share/icons/hicolor/128x128/apps/micdeck.png
rm -rf ~/.local/share/cinnamon/applets/micdeck@hendrik4k
rm -f ~/.config/autostart/micdeck.desktop
sudo rm -f /etc/udev/rules.d/70-micdeck.rules
```

Settings and your own device pictures stay in `~/.config/micdeck/`, the device log in `~/.local/state/micdeck/`; delete those folders too if you want nothing left. With a package, "Start at login" also leaves `~/.config/autostart/micdeck.desktop` behind (switch it off before removing, or delete the file).

</details>

<details>
<summary><b>🔒 Privacy</b></summary>

No accounts, no cloud, no telemetry. MicDeck only goes online when you click the version in the right-click menu on Windows: then it asks GitHub for the newest version. Audio is processed in memory only for the level meter and the microphone test, and is never stored or sent anywhere. MicDeck only writes settings you switch yourself to the device, and never firmware.

</details>

<details>
<summary><b>🧪 Test status</b></summary>

| Part | Status |
|---|---|
| Automated tests (protocol, readiness rules, setting rules, level maths, speech detection, PipeWire, charging case) | ✅ 147 passed on Windows; Linux and Windows run on every push |
| All 11 writable settings switched and restored on real hardware, each acknowledged and read back within 0.1–0.2 s | ✅ firmware 02.03.17.00 |
| Plug, unplug, replug while running | ✅ on the device |
| Mute button flips the receiver's switch, warning when another program unmutes | ✅ on the device |
| Charging-case dictation with the Claude app | ✅ on the device |
| Cinnamon applet: menu on hover, click opens MicDeck, live level | ✅ Cinnamon 6.6 |
| Language switch German/English, Setup card | ✅ in the browser preview; ⏳ AppImage on other distributions |
| Windows: control interface set up with one click, all 11 settings switched and restored, side button mutes | ✅ on the device, Windows 11 25H2 |
| Two transmitters at once, real programs like OBS or Discord in parallel | ⏳ not tested yet |

Check the write path yourself with `cargo run -p usb-link --example settings_roundtrip` (quit MicDeck first; every value is restored).

</details>

<details>
<summary><b>🛠️ Layout and protocol</b></summary>

```
crates/dji-protocol   DJI status protocol (vendored from DJI-Mic-Control, see THIRD_PARTY.md)
crates/micdeck-core   state, readiness rules, level maths, demo scenarios, no hardware access
crates/usb-link       USB: hot-plug, permissions, status frames, setting changes
crates/audio-pw       PipeWire: inputs, default input, mute, level meter
app/src-tauri         Tauri app, panel, D-Bus interface for the applet, dictation
app/src               interface (Svelte 5 + TypeScript)
packaging/            udev rule, Cinnamon applet, menu entry, package scripts
docs/                 protocol notes, pictures
```

The receiver's status protocol is documented in [docs/protocol/PROTOCOL.md](docs/protocol/PROTOCOL.md) (from DJI-Mic-Control). MicDeck adds one finding from real hardware: on v1 firmware, bit `0x02` of a transmitter's flags byte is set while it sits in the charging case (`0x26` docked, `0x24` taken out), the same bit v2 firmware reports as "charging".

</details>

## Windows

MicDeck runs on Windows 11 with the same window and a tray icon. Through Windows' own audio system (Core Audio) it does:

- receiver detection over USB and the traffic light
- radio link, battery and the device settings (noise cancelling, low cut, …), after one click in the Setup card
- the DJI input, a button that makes it the default microphone, which programs record from it
- mute / unmute, level meter and the microphone test
- taskbar icon: hovering shows a card with the microphone level, left click shows the window, right click opens a menu with mute, input selection and quit; a click on the version at its top looks for updates

**Battery, radio link and settings:** they travel over a control interface of the receiver for which Windows loads no driver by itself. The Setup card on the first page fixes that with one click: it puts the WinUSB driver that Windows already includes on this one interface, nothing is downloaded. Windows asks for administrator rights once. Sound and buttons keep their drivers; MicDeck checks that afterwards and takes the change back if something is off. It doesn't start while a program is recording. To undo it, quit MicDeck and run this in PowerShell:

```powershell
Start-Process "$env:LOCALAPPDATA\MicDeck\micdeck.exe" '--winusb=remove' -Verb RunAs -Wait
```

**Easy on the graphics card:** moving parts run at 30 frames per second. When the window is covered or minimized, or another program runs in full screen, MicDeck stops drawing and carries on as soon as you look at it again.

**Start with Windows:** off by default, a switch on the *App* page. MicDeck then starts in the background with just its taskbar icon. The switch sets one entry for your user account (`HKCU\…\CurrentVersion\Run`), which "Remove" in the setup takes away again.

Linux only: charging-case dictation and the panel applet.

**Setup:** a Windows 11 wizard in light or dark, German or English, like Windows itself. An update quits the running MicDeck, backs up your settings (`settings.backup.json` next to them), keeps them and starts MicDeck again. Started again with the same version, the setup offers **Change** (Start menu entry, desktop icon), **Repair** and **Remove**; a desktop icon you deleted stays deleted. "Remove" asks whether to delete your settings too. If a step fails, "Report a problem" opens a prepared GitHub issue and shows the setup log (`%TEMP%\MicDeck-Setup.log`). For scripts: `MicDeck-Setup-x64.exe /S` installs or updates without questions (`/NS` without shortcuts, `/R` starts MicDeck afterwards), `uninstall.exe /S` removes it (`/DELETEDATA` deletes the settings as well).

Build it yourself: Rust (`x86_64-pc-windows-msvc` or `-gnullvm`) and Node.js with pnpm, then `pnpm -C app install` and `pnpm -C app tauri build`. The installer ends up in `target\release\bundle\nsis\`. Settings live in `%APPDATA%\micdeck`.

## License

MicDeck is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. `crates/dji-protocol` is The Unlicense (public domain), as in its upstream. Third-party components, the AI-generated pictures and what was changed are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
