<p align="right"><a href="README.de.md"><img src="docs/screenshots/flag-de.svg" height="22" alt="Deutsch" title="Deutsch"></a>&nbsp;<a href="README.md"><img src="docs/screenshots/flag-gb.svg" height="22" alt="English" title="English"></a></p>

# MicDeck – die DJI-Mic-Mini-App für Linux und Windows

**Die Desktop-App zum DJI Mic Mini und Mini 2: Ein Blick zeigt dir, ob Empfänger und Mikro an sind und ob wirklich Ton am PC ankommt.**

<p align="center"><img src="https://img.shields.io/badge/Linux-Fedora%20%7C%20Ubuntu%20%7C%20Mint-3c6eb4" alt="Linux"> <img src="https://img.shields.io/badge/Windows-11-0078d4" alt="Windows 11"> <img src="https://img.shields.io/github/v/release/Hendrik4K/micdeck?label=Version&color=2fd27a" alt="Version"> <img src="https://img.shields.io/badge/Cloud-keine-555" alt="Cloud: keine"> <img src="https://img.shields.io/badge/Lizenz-MIT%20%7C%20Apache--2.0-555" alt="Lizenz"></p>

<p align="center"><img src="docs/screenshots/ablauf-de.webp" width="820" alt="MicDeck in Kürze: Grün heißt einsatzbereit, ein Klick schaltet stumm, das Drehrad des Empfängers wird mitgezeigt, Backup-Aufnahme einschalten und auf der Startseite mit einem Klick wieder ausschalten"></p>

DJI hat für das Mic Mini keine Desktop-App. MicDeck füllt die Lücke: Es liest den Empfänger über USB, schaut in PipeWire nach, ob der Ton wirklich ankommt, und fasst alles zu einer Ampel zusammen. Grün heißt: Reden, es läuft. Dazu schaltest du Rauschminderung, Mono/Stereo und Co. wie in der DJI-App, nur eben am PC.

> **Inoffiziell und auf eigene Gefahr.** MicDeck ist ein unabhängiges Hobbyprojekt, nicht von DJI oder Anthropic. „DJI“ und „DJI Mic Mini“ stehen hier nur, um das Gerät zu benennen. MicDeck kann Einstellungen an Empfänger und Sender ändern. Es sendet nur Befehle, die am echten Gerät getestet wurden, eine Gewährleistung gibt es aber nicht (siehe Lizenzen).

**Deutsch und Englisch:** In der App eine Flagge antippen, das Panel-Menü wechselt mit. Ohne Wahl spricht MicDeck die Sprache deines Systems.

<p align="center"><a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-x86_64.AppImage"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/badges/download-appimage-de-dark.svg"><img src="docs/badges/download-appimage-de.svg" height="64" alt="AppImage – ohne Installation"></picture></a>&nbsp;<a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-amd64.deb"><img src="docs/badges/download-deb-de.svg" height="64" alt="Ubuntu · Mint (.deb)"></a>&nbsp;<a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-x86_64.rpm"><img src="docs/badges/download-rpm-de.svg" height="64" alt="Fedora · openSUSE (.rpm)"></a></p>

<p align="center"><a href="https://github.com/Hendrik4K/micdeck/releases/latest/download/MicDeck-Setup-x64.exe"><img src="docs/badges/download-windows-de.svg" height="64" alt="Download für Windows 11 – kostenlos, ohne Adminrechte"></a></p>

> Diese Seite beschreibt den aktuellen Quellcode, Version 26.12.28.7 (Jahr, Monat, Tag). Der Download kann etwas älter sein: Das Versions-Schild oben zeigt, was du bekommst.

<details>
<summary><b>🚀 Schnellstart</b></summary>

**Runterladen, starten, fertig.** Die neueste Version liegt unter [Releases](https://github.com/Hendrik4K/micdeck/releases/latest):

| Datei | Für | So geht's |
|---|---|---|
| `MicDeck_…_amd64.AppImage` | jede Distribution | ausführbar machen (Rechtsklick → Eigenschaften → Zugriffsrechte, oder `chmod +x`), doppelklicken |
| `MicDeck-….x86_64.rpm` | Fedora, openSUSE | Fedora: `sudo dnf install ./MicDeck-*.rpm`<br>openSUSE: `sudo zypper install --allow-unsigned-rpm ./MicDeck-*.rpm` |
| `MicDeck_…_amd64.deb` | Ubuntu, Linux Mint, Debian | `sudo apt install ./MicDeck_*.deb` |

Dann Empfänger einstecken und MicDeck starten. Beim ersten Start zeigt eine Karte **Einrichtung**, was noch fehlt, mit je einem Knopf:

- **USB-Berechtigung:** damit MicDeck Funkverbindung, Akku und Einstellungen lesen darf (fragt einmal nach deinem Passwort; RPM und DEB bringen sie schon mit).
- **Standard-Mikrofon:** macht das DJI zum Standard unter Linux, dann nehmen Discord, Browser und Co. es automatisch.
- **Panel-Symbol** (Cinnamon): setzt das MicDeck-Applet neben die Symbolleiste.
- **Startmenü** (AppImage): nimmt MicDeck ins Menü auf, damit du die Datei nicht suchen musst.

Braucht PipeWire (auf aktuellen Distributionen Standard) und für alle drei Dateien glibc 2.39 oder neuer (Ubuntu 24.04, Mint 22, Fedora 40, Debian 13, openSUSE Tumbleweed und neuer). Startet die AppImage unter Ubuntu 24.04 oder Mint 22 nicht, fehlt meist FUSE 2: `sudo apt install libfuse2t64`.

**Windows 11:** `MicDeck-Setup-x64.exe` starten. Es prüft zuerst deinen PC, dann installiert „Schnell einrichten (empfohlen)“ MicDeck nur für dein Benutzerkonto (ohne Adminrechte), legt einen Eintrag im Startmenü an (damit findet ihn die Windows-Suche), ein Symbol auf dem Desktop und startet MicDeck; unter „Anpassen“ lässt du davon weg, was du nicht willst. Dieselbe Datei noch einmal gestartet ändert, repariert oder entfernt MicDeck, entfernen geht auch unter Einstellungen → Apps. Windows SmartScreen warnt eventuell, weil die Datei nicht signiert ist: „Weitere Informationen“ → „Trotzdem ausführen“. Was unter Windows geht, steht unter [Windows](#windows).

**Du bist ein entspannter Typ oder ein entspanntes Girl?** Dann gib einfach diesen Prompt an deinen KI-Agenten (z. B. Claude Code oder Codex auf deinem PC). Er schaut nach, was schon da ist und was fehlt, und fragt dich bei allem, was er ändern will.

```text
Hilf mir, MicDeck (github.com/Hendrik4K/micdeck) auf diesem Linux-PC einzurichten, damit ich mein DJI Mic Mini am PC überwachen und einstellen kann.
Prüfe zuerst nur und frag mich vor jeder Änderung:
1. Welche Distribution und welcher Desktop laufen hier? Läuft PipeWire mit WirePlumber (`wpctl status`)?
2. Such aus dem neuesten Release (github.com/Hendrik4K/micdeck/releases/latest) die passende Datei aus: RPM für Fedora/openSUSE, DEB für Ubuntu/Mint/Debian, sonst die AppImage. Zeig mir vor dem Download die Datei und ihre SHA256 aus SHA256SUMS.txt.
3. Installiere das Paket erst nach meinem OK, das Passwort tippe ich selbst. RPM und DEB bringen eine udev-Regel mit, die nur dem angemeldeten Benutzer Zugriff auf den Empfänger gibt.
4. Stecke ich den Empfänger ein, prüf mit `lsusb | grep 2ca3`, ob er erkannt wird, und mit `wpctl status`, ob sein Audioeingang da ist.
5. Starte MicDeck und geh mit mir die Karte „Einrichtung“ auf der ersten Seite durch.
6. Sag mir am Ende, woran ich sehe, dass alles grün ist.
```

**Selbst bauen und entwickeln (für Bastler):** Rust ab 1.90, Node.js mit pnpm, clang und die Entwicklungspakete für WebKitGTK 4.1, librsvg, libxdo und PipeWire (Fedora: `sudo dnf install webkit2gtk4.1-devel librsvg2-devel libxdo-devel pipewire-devel clang rust cargo nodejs`; Ubuntu/Debian: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libpipewire-0.3-dev libspa-0.2-dev libclang-dev clang pkg-config libxdo-dev libssl-dev patchelf file rpm`, Rust über [rustup](https://rustup.rs)), dann im Projektordner:

```bash
pnpm -C app install
cargo test --workspace
pnpm -C app tauri dev                 # mit echtem Empfänger
pnpm -C app tauri dev -- -- --demo    # Demo-Modus ohne Gerät
pnpm -C app dev                       # nur die Oberfläche im Browser, http://127.0.0.1:1420
pnpm -C app tauri build               # AppImage, RPM und DEB in target/release/bundle/
```

Ohne das Paket `clang` findet libclang beim Bauen der PipeWire-Anbindung seine eigenen Header (`stdbool.h`) nicht. Als Notlösung zeigt `.cargo/config.toml` auf `/usr/lib/clang/22/include`; passe die Zahl an, wenn deine clang-Version anders ist.

</details>

<details open>
<summary><b>💡 Was es kann</b></summary>

- **Ampel auf einen Blick**<br>Grün (einsatzbereit), Gelb (verbunden, aber z. B. stumm, kein Ton oder nicht das Standard-Mikrofon), Rot (nicht verbunden). Zu jedem Zustand gibt es eine Prüfliste und einen konkreten Tipp.
- **Menü im Panel, wenn du drüberfährst**<br>Unter Cinnamon geht beim Drüberfahren ein Menü auf: Status, Live-Pegel, Stummschalten und die wichtigsten Schalter. Ein Klick aufs Symbol öffnet MicDeck. Nimmt gerade ein Programm auf, pulsiert das Symbol.
- **Geräteeinstellungen wie in der DJI-App**<br>Rauschminderung (an/aus, Einfach/Stark), Mono/Stereo, Backup-Aufnahme, Hochpassfilter, Clipping-Kontrolle, automatische Abschaltung, Empfänger mit der Kamera ein- und ausschalten, Sendertaste, Mikrofon-LED. Eine Änderung zählt erst, wenn der Empfänger sie bestätigt **und** den neuen Wert zurückmeldet.
- **Live-Pegel**<br>In dBFS, mit Übersteuerungsanzeige und Lautstärke in Worten („Flüsterleise“ … „Sehr laut“). Ein Klick auf einen Wert zeigt stattdessen 0 bis 100 %, auch in der Karte über dem Symbol in der Taskleiste. Gemessen wird nur im Arbeitsspeicher, solange eine Anzeige sichtbar ist.
- **Großer Stumm-Knopf**<br>Schaltet den Schalter im Empfänger selbst um. Dann kommt bei keinem Programm mehr Ton an. Hebt ein anderes Programm die Stummschaltung auf, warnt MicDeck. Unter Windows geht es auch mit der Taste seitlich am Mikrofon: einmal kurz tippen, und ein kurzer Ton sagt dir, ob du stumm oder wieder an bist (beides auf der Seite „App“ abschaltbar).
- **Andere Programme leiser, wenn jemand spricht (Windows)**<br>Spricht jemand in Discord, Teams oder Zoom oder antwortet Claude, werden Musik, Videos und Spiele leiser und kommen danach auf ihre alte Lautstärke zurück. Wie weit, stellst du auf der Seite „App“ ein; ab Werk ist es aus. Läuft [Kopfhörerpegel](https://github.com/Hendrik4K/Kopfhoererpegel), das dasselbe kann, hat es Vorrang, und MicDeck rührt keine Lautstärke an.
- **Mikrofontest**<br>Einfach reden: MicDeck nimmt auf, bis du eine kurze Pause machst, und spielt es dir vor. Nichts wird gespeichert.
- **Ladecase-Tricks**<br>Zeigt „lädt“, wenn der Sender im Case liegt. Optional: Im Case stumm schalten. Und experimentell: Sender raus startet das Diktat in der Claude-App, Sender rein schickt die Nachricht ab.
- **Einstecken, abziehen, wieder einstecken**<br>Alles im laufenden Betrieb, ohne Neustart.
- **Eigene Gerätebilder**<br>MicDeck bringt Bilder von Empfänger und Sender mit (KI-generiert, ohne Logos). Schalte auf der Seite „App“ „Eigene Bilder hochladen“ ein, bleib etwa 5 Sekunden mit der Maus auf einem Gerät, bis sich der Kreis schließt, dann „PNG hochladen“ klicken und dein eigenes Foto einsetzen. „Standard“ holt das mitgelieferte Bild zurück. Im mitgelieferten Bild dreht sich das Rad des Empfängers mit, der eingestellte Wert wird orange (über einem eigenen Bild steht er daneben), und die Lämpchen zeigen, was am Empfänger leuchtet: grün verbunden, gelb mit Rauschminderung, grün blinkend ohne Mikrofon; der Schein am oberen Rand steht für Mono (grün) oder Stereo (türkis).

<ins>Warum es das gibt:</ins> DJI liefert keine Linux-App, und die vorhandenen Community-Tools ([DJI-Mic-Control](https://github.com/ShadowBitBasher/DJI-Mic-Control), [dji-mic-mo](https://github.com/usokawa/dji-mic-mo)) sprechen zwar mit dem Empfänger, prüfen aber nicht den Teil, der unter Linux meistens hakt: ob der Ton wirklich bei PipeWire ankommt.

</details>

<details>
<summary><b>📷 Mehr Bilder</b></summary>

<p align="center"><img src="docs/screenshots/ablauf-panel.webp" width="820" alt="Maus auf das MicDeck-Symbol im Panel, Menü mit Pegel, Klick öffnet MicDeck, Rauschminderung einschalten, Einstellungen öffnen"></p>

<p align="center"><img src="docs/screenshots/ablauf-bild.webp" width="820" alt="Maus 5 Sekunden auf dem Empfänger: der Kreis schließt sich, PNG hochladen setzt ein eigenes Bild ein, Standard holt das mitgelieferte zurück"></p>

| Geräteeinstellungen | Diagnose |
|---|---|
| ![Geräteeinstellungen](docs/screenshots/device.png) | ![Diagnose](docs/screenshots/diagnose.png) |
| **Empfänger an, kein Sender** | **Nicht verbunden** |
| ![Kein Sender](docs/screenshots/no-transmitter.png) | ![Nicht verbunden](docs/screenshots/unplugged.png) |

*Alle Bilder und Animationen zeigen Demo-Daten aus der Browser-Vorschau, keine echten Messwerte. Desktop und Panel in der Animation mit dem Panel-Symbol sind nachgestellt, sie zeigt noch eine ältere Fassung.*

</details>

<details>
<summary><b>🧰 Voraussetzungen</b></summary>

**Getestet:** DJI Mic Mini 2 (MicDeck nennt es „DJI Mic Mini“, Windows „DJI Mic 3 (Wireless Mic Rx)“; Empfänger USB `2ca3:4011`, Firmware 02.03.17.00 und früher 01.01.00.56), ein Sender, Fedora 44 mit Cinnamon auf X11, PipeWire 1.6, WirePlumber 0.5; Windows 11 25H2.

**Nicht getestet:** DJI Mic Mini 2S, zwei Sender gleichzeitig, Wayland, andere Desktops, AppImage und DEB auf anderen Distributionen. Rückmeldungen und Fixes sind willkommen.

**USB-Zugriff:** Ton und Pegel funktionieren ohne. Für die Statusdaten des Empfängers (Sender verbunden, Akku, Einstellungen) braucht MicDeck Zugriff auf genau dieses USB-Gerät. RPM und DEB installieren dafür `packaging/70-micdeck.rules` (bei der AppImage erledigt das die Karte „Einrichtung“), die den Zugriff nur dem gerade angemeldeten Benutzer gibt (`uaccess`), ohne `0666` und ohne extra Gruppe. Von Hand:

```bash
sudo install -m 0644 packaging/70-micdeck.rules /etc/udev/rules.d/70-micdeck.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=2ca3
```

**Für das Diktat über das Ladecase:** X11, die Claude-Desktop-App und deren Diktat-Kürzel auf dem Standard **Strg+D**.

</details>

<details>
<summary><b>🎛️ Bedienung im Detail</b></summary>

- **Seiten:** *MicDeck* (Gerätebühne, Audio-Monitor mit Stumm-Knopf und Mikrofontest, Schnelleinstellungen), *Einstellungen*, *Diagnose* und *App*. `micdeck --page=device` öffnet eine Seite direkt (`overview`, `device`, `diagnose`, `app`).
- **Panel:** Mit dem Cinnamon-Applet öffnet Drüberfahren das Menü, ein Klick aufs Symbol, aufs Bild oder aufs Zahnrad öffnet MicDeck. Ohne Applet gibt es ein normales Panel-Symbol mit Menü per Rechtsklick. Fenster schließen versteckt MicDeck ins Panel.
- **Was MicDeck nie sendet:** Externer Lautsprecher ohne Stecker (startet den Empfänger neu, bitte in der DJI-App ändern), Klangfarbe (nur Mic Mini 2), Verstärkung (nur am Drehrad, wird angezeigt), Firmware-Updates (nur DJI-App). Dazu gelten dieselben Regeln wie in der DJI-App: Backup-Aufnahme nur in Mono, Einfach/Stark nur mit eingeschalteter Rauschminderung, Sender-Einstellungen nur mit eingeschaltetem Sender. Mit nur einem Sender bleibt MicDeck auf Mono.
- **Geräte-Protokoll:** Jeder Schritt einer Änderung steht 30 Minuten lang unter *Diagnose* und in `~/.local/state/micdeck/device-writes.log`.
- **Eigene Gerätebilder:** Maus 5 Sekunden auf dem Gerät lassen, „PNG hochladen“ wählen (auch WebP oder JPEG, am besten freigestellt, höchstens 10 MB). MicDeck kopiert das Bild nach `~/.config/micdeck/devices/`, das Original darf danach weg. Das vorige Bild bleibt dort als `receiver-vorher.png` bzw. `transmitter-vorher.png`. Von Hand geht es auch: `receiver.png` und `transmitter.png` in den Ordner legen und MicDeck neu starten. Wo die Statuslämpchen sitzen, sagt eine optionale `leds.json` im selben Ordner, in Prozent des Bildes:
  `{"receiver": {"power": [25, 56], "unit1": [13, 24], "unit2": [22, 27]}, "transmitter": {"status": [76, 56]}}`
- **Im Ladecase stumm:** Sender 1 ins Case schaltet stumm, rausnehmen hebt es auf. Will in der Zeit ein Programm aufnehmen (etwa der Browser), gibt MicDeck das Mikro nur dafür frei und schaltet 2 s danach wieder stumm. Eine Stummschaltung per Knopf hebt MicDeck nie auf.
- **Symbol in der Taskleiste unter Windows:** Es schüttelt sich kurz, wenn das Mikrofon stumm oder wieder an ist, dabei läuft die neue Farbe einmal um den Ring. Sind in Windows die „Animationseffekte“ aus, wechselt nur die Farbe.
- **Seitentaste unter Windows:** Windows hält einen Druck für die Taste „Lauter“. Solange das Stummschalten mit der Seitentaste an ist und der Empfänger steckt, achtet MicDeck auf genau diese Taste und schluckt sie, wenn der Empfänger im selben Moment einen Druck meldet. Weder die Lautstärke noch ihre Anzeige reagiert dann. Lautstärketasten von Tastatur und Kopfhörer gehen weiter. Von allen anderen Tasten wird nur die Nummer verglichen, gespeichert wird nichts.
- **Diktat über das Ladecase (experimentell):** Sender 1 raus holt das Claude-Fenster nach vorn und drückt Strg+D. Sender rein wartet 1 s aufs Satzende, drückt Strg+D, wartet 2 s auf den Text und schickt mit Enter ab. Tasten gehen nur ans Claude-Fenster; lässt es sich nicht nach vorn holen, passiert nichts.
- **Sprache:** Die Flaggen auf der Seite *Einstellungen* (neben dem Gerätenamen) und auf der Seite *App* schalten zwischen Deutsch und Englisch um. Die Wahl wird gemerkt, ohne sie folgt MicDeck der Systemsprache.
- **Beim Anmelden starten** legt `~/.config/autostart/micdeck.desktop` an (startet nur im Panel) und entfernt ihn beim Ausschalten wieder. Einstellungen liegen in `~/.config/micdeck/settings.json`.
- **Demo-Modus:** `micdeck --demo` zeigt alle zwölf Szenarien, `micdeck --demo=no-transmitter` eins davon.
- **Fehlersuche:** `RUST_LOG=info,usb_link=debug,audio_pw=debug micdeck`; mit `usb_link=trace` siehst du jedes Statuspaket des Empfängers als Hex.

</details>

<details>
<summary><b>🗑️ Deinstallieren</b></summary>

Zuerst das Symbol aus dem Panel nehmen (Rechtsklick → Entfernen), dann:

- **RPM oder DEB:** Das Paket heißt `mic-deck`. `sudo dnf remove mic-deck` (Fedora), `sudo zypper remove mic-deck` (openSUSE) oder `sudo apt remove mic-deck` (Ubuntu, Mint, Debian). Damit verschwinden auch udev-Regel und Panel-Applet.
- **AppImage:** Datei löschen und das, was die Karte „Einrichtung“ angelegt hat:

```bash
rm -f ~/.local/share/applications/micdeck.desktop ~/.local/share/icons/hicolor/128x128/apps/micdeck.png
rm -rf ~/.local/share/cinnamon/applets/micdeck@hendrik4k
rm -f ~/.config/autostart/micdeck.desktop
sudo rm -f /etc/udev/rules.d/70-micdeck.rules
```

Einstellungen und eigene Gerätebilder bleiben in `~/.config/micdeck/`, das Geräte-Protokoll in `~/.local/state/micdeck/`; lösch die Ordner mit, wenn nichts übrig bleiben soll. Beim Paket bleibt nach „Beim Anmelden starten“ außerdem `~/.config/autostart/micdeck.desktop` liegen (vorher ausschalten oder die Datei löschen).

</details>

<details>
<summary><b>🔒 Datenschutz</b></summary>

Keine Konten, keine Cloud, keine Telemetrie. Ins Internet geht MicDeck nur, wenn du unter Windows im Rechtsklick-Menü auf die Version klickst: Dann fragt es GitHub nach der neuesten Version. Der Ton wird nur für die Pegelanzeige und den Mikrofontest im Arbeitsspeicher verarbeitet und nie gespeichert oder verschickt. Auf das Gerät schreibt MicDeck nur Einstellungen, die du selbst umschaltest, und nie Firmware.

</details>

<details>
<summary><b>🧪 Teststand</b></summary>

| Teil | Stand |
|---|---|
| Automatische Tests (Protokoll, Ampel-Regeln, Sperrregeln, Pegel, Spracherkennung, PipeWire, Ladecase) | ✅ 147 bestanden unter Windows; Linux und Windows laufen bei jedem Push |
| Alle 11 schaltbaren Einstellungen am echten Gerät umgeschaltet und zurückgestellt, jede bestätigt und nach 0,1–0,2 s zurückgelesen | ✅ Firmware 02.03.17.00 |
| Einstecken, Abziehen, Wiedereinstecken im laufenden Betrieb | ✅ am Gerät |
| Stumm-Knopf schaltet den Schalter im Empfänger, Warnung bei fremdem Entstummen | ✅ am Gerät |
| Diktat über das Ladecase mit der Claude-App | ✅ am Gerät |
| Cinnamon-Applet: Menü beim Drüberfahren, Klick öffnet MicDeck, Pegel live | ✅ Cinnamon 6.6 |
| Sprachwechsel Deutsch/Englisch, Karte „Einrichtung“ | ✅ in der Browser-Vorschau; ⏳ AppImage auf anderen Distributionen |
| Windows: Steuerung mit einem Klick eingerichtet, alle 11 Einstellungen umgeschaltet und zurückgestellt, Seitentaste schaltet stumm | ✅ am Gerät, Windows 11 25H2 |
| Zwei Sender gleichzeitig, echte Programme wie OBS oder Discord parallel | ⏳ noch nicht getestet |

Den Weg zum Gerät prüfst du selbst mit `cargo run -p usb-link --example settings_roundtrip` (MicDeck vorher beenden; jeder Wert wird wiederhergestellt).

</details>

<details>
<summary><b>🛠️ Aufbau und Protokoll</b></summary>

```
crates/dji-protocol   DJI-Statusprotokoll (aus DJI-Mic-Control übernommen, siehe THIRD_PARTY.md)
crates/micdeck-core   Zustand, Ampel-Regeln, Pegel-Mathematik, Demo-Szenarien, ohne Hardwarezugriff
crates/usb-link       USB: Hotplug, Rechte, Statusdaten lesen, Einstellungen schreiben
crates/audio-pw       PipeWire: Eingänge, Standard-Mikrofon, stumm, Pegelmessung
app/src-tauri         Tauri-App, Panel, D-Bus-Schnittstelle fürs Applet, Diktat
app/src               Oberfläche (Svelte 5 + TypeScript)
packaging/            udev-Regel, Cinnamon-Applet, Menüeintrag, Paket-Skripte
docs/                 Protokoll, Bilder
```

Das Statusprotokoll des Empfängers steht in [docs/protocol/PROTOCOL.md](docs/protocol/PROTOCOL.md) (aus DJI-Mic-Control). MicDeck ergänzt einen Fund vom echten Gerät: Bei Firmware v1 ist Bit `0x02` im Flag-Byte eines Senders gesetzt, solange er im Ladecase liegt (`0x26` drin, `0x24` draußen), dasselbe Bit, das Firmware v2 als „lädt“ meldet.

</details>

## Windows

MicDeck läuft unter Windows 11 mit demselben Fenster und einem Symbol im Infobereich. Über das Windows-eigene Audiosystem (Core Audio) kann es:

- den Empfänger am USB erkennen und die Ampel zeigen
- Funkverbindung, Akku und die Geräteeinstellungen (Rauschminderung, Hochpassfilter, …), nach einem Klick in der Karte „Einrichtung“
- den DJI-Eingang finden, ihn per Knopf zum Standard-Mikrofon machen und anzeigen, welche Programme gerade aufnehmen
- stummschalten, Pegel anzeigen und den Mikrofontest
- Symbol in der Taskleiste: Maus darauf zeigt eine Karte mit Mikrofonpegel, Lautstärke in Worten und kurz dem Akku, Linksklick zeigt das Fenster, Rechtsklick öffnet ein Menü mit Stummschalten, Eingangswahl und Beenden; ein Klick auf die Version oben darin sucht nach Updates

**Akku, Funk und Einstellungen:** Sie laufen über eine Steuer-Schnittstelle des Empfängers, für die Windows von selbst keinen Treiber lädt. Die Karte „Einrichtung“ auf der ersten Seite erledigt das mit einem Klick: Sie setzt den WinUSB-Treiber, den Windows schon mitbringt, auf genau diese eine Schnittstelle, heruntergeladen wird nichts. Windows fragt einmal nach Administratorrechten. Ton und Tasten behalten ihre Treiber; MicDeck prüft das danach und nimmt die Änderung zurück, wenn etwas nicht stimmt. Solange ein Programm aufnimmt, startet es nicht. Rückgängig machst du es so: MicDeck beenden, dann in der PowerShell:

```powershell
Start-Process "$env:LOCALAPPDATA\MicDeck\micdeck.exe" '--winusb=remove' -Verb RunAs -Wait
```

**Schont die Grafikkarte:** Bewegte Teile laufen mit 30 Bildern pro Sekunde. Ist das Fenster verdeckt oder minimiert oder läuft ein anderes Programm im Vollbild, zeichnet MicDeck nichts und macht weiter, sobald du wieder hinschaust.

**Mit Windows starten:** ab Werk aus, ein Schalter auf der Seite „App“. MicDeck startet dann im Hintergrund, nur mit dem Symbol in der Taskleiste. Der Schalter setzt einen einzigen Eintrag für dein Benutzerkonto (`HKCU\…\CurrentVersion\Run`), „Entfernen“ im Setup nimmt ihn wieder weg.

Nur unter Linux: Ladecase-Diktat und Panel-Applet.

**Setup:** ein Windows-11-Assistent in hell oder dunkel, Deutsch oder Englisch, wie Windows selbst. Ein Update beendet das laufende MicDeck, sichert deine Einstellungen (`settings.backup.json` daneben), behält sie und startet MicDeck wieder. Mit derselben Version noch einmal gestartet bietet das Setup **Ändern** (Startmenü-Eintrag, Desktop-Symbol), **Reparieren** und **Entfernen**; ein Desktop-Symbol, das du gelöscht hast, bleibt gelöscht. „Entfernen“ fragt, ob die Einstellungen auch weg sollen. Scheitert ein Schritt, öffnet „Problem melden“ ein vorbereitetes GitHub-Issue und zeigt das Setup-Log (`%TEMP%\MicDeck-Setup.log`). Für Skripte: `MicDeck-Setup-x64.exe /S` installiert oder aktualisiert ohne Fragen (`/NS` ohne Verknüpfungen, `/R` startet MicDeck danach), `uninstall.exe /S` entfernt es (`/DELETEDATA` löscht auch die Einstellungen).

Selbst bauen: Rust (`x86_64-pc-windows-msvc` oder `-gnullvm`) und Node.js mit pnpm, dann `pnpm -C app install` und `pnpm -C app tauri build`. Der Installer liegt danach in `target\release\bundle\nsis\`. Die Einstellungen liegen in `%APPDATA%\micdeck`.

## Lizenz

MicDeck steht wahlweise unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE). `crates/dji-protocol` ist The Unlicense (gemeinfrei), wie im Original. Fremde Bestandteile, die KI-generierten Bilder und was geändert wurde, stehen in [THIRD_PARTY.md](THIRD_PARTY.md).
