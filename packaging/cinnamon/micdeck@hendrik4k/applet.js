// MicDeck in the Cinnamon panel: an icon for the receiver's state and a
// menu that opens when the mouse rests on it (or on click) with status,
// live level, the microphone's battery, mute, the dock switches and the
// default audio input.
//
// Talks to the MicDeck app over the session bus (io.github.hendrik4k.MicDeck,
// see app/src-tauri/src/panel_bus.rs). While this applet owns
// io.github.hendrik4k.MicDeck.Applet, MicDeck hides its own tray icon.

const Applet = imports.ui.applet;
const PopupMenu = imports.ui.popupMenu;
const Mainloop = imports.mainloop;
const St = imports.gi.St;
const Gio = imports.gi.Gio;
const GLib = imports.gi.GLib;
const Clutter = imports.gi.Clutter;

const BUS = "io.github.hendrik4k.MicDeck";
const PATH = "/io/github/hendrik4k/MicDeck";
const APPLET_NAME = "io.github.hendrik4k.MicDeck.Applet";

const IFACE = `<node><interface name="io.github.hendrik4k.MicDeck">
  <method name="State"><arg type="s" direction="out"/></method>
  <method name="SetMuted"><arg type="b" direction="in"/></method>
  <method name="ShowWindow"/>
  <method name="RestartReceiver"/>
  <method name="SetAppSetting"><arg type="s" direction="in"/><arg type="b" direction="in"/></method>
  <method name="SetDefaultInput"><arg type="s" direction="in"/></method>
  <signal name="StateChanged"><arg type="s"/></signal>
  <signal name="Level"><arg type="d"/></signal>
</interface></node>`;
const MicDeckProxy = Gio.DBusProxy.makeProxyWrapper(IFACE);

// Hover: open after this long resting on the icon, close this long after
// the pointer left both icon and menu.
const OPEN_DELAY_MS = 250;
const CLOSE_DELAY_MS = 450;
const SENT_SHOWN_MS = 1500;
const PULSE_MS = 700;
const SPIN_MS = 100;
const SPIN_FRAMES = 12;

const SEGMENTS = 16;
const FLOOR_DB = -60;
// The dB value turns yellow from here on (80 % of the bar).
const LOUD_DB = -12;
const BATTERY_W = 60;
const SEGMENT_W = 10;
const BATTERY_BARS = 6;

const COLORS = {
    ok: "#3ddc68", warn: "#ffc233", error: "#ff4b4b", pending: "#19d0c0", off: "#8d7f96",
    accent: "#ff8a1f",
};

const TEXT = {
    de: {
        notRunning: "MicDeck läuft nicht", start: "MicDeck starten", open: "MicDeck öffnen",
        mute: "Stummschalten", dockDictation: "Diktat über Ladecase", dockMute: "Im Ladecase stumm",
        restart: "Empfänger neu starten", input: "Audioeingang",
        demo: "Demo", recording: "Diktat läuft",
        sending: "Wird gesendet …", sent: "Gesendet", muted: "Stummgeschaltet",
    },
    en: {
        notRunning: "MicDeck is not running", start: "Start MicDeck", open: "Open MicDeck",
        mute: "Mute", dockDictation: "Dictation via charging case", dockMute: "Mute in charging case",
        restart: "Restart receiver", input: "Audio input",
        demo: "Demo", recording: "Dictating",
        sending: "Sending …", sent: "Sent", muted: "Muted",
    },
};
// The system language until MicDeck says which one the user picked.
let T = TEXT[(GLib.get_language_names()[0] || "en").startsWith("de") ? "de" : "en"];

class MicDeckApplet extends Applet.IconApplet {
    constructor(metadata, orientation, panelHeight, instanceId) {
        super(orientation, panelHeight, instanceId);
        this._path = metadata.path;
        this._state = null;
        this._proxy = null;
        this._connecting = null;
        this._signals = [];
        this._sentTimer = 0;
        this._openTimer = 0;
        this._closeTimer = 0;
        this._pulseTimer = 0;
        this._spinTimer = 0;
        this._byHover = false;

        this._setIcon("off");
        this.set_applet_tooltip("");

        this.menuManager = new PopupMenu.PopupMenuManager(this);
        this.menu = new Applet.AppletPopupMenu(this, orientation);
        this.menuManager.addMenu(this.menu);
        this._buildMenu();
        this.menu.connect("open-state-changed", (m, open) => {
            if (!open) this._byHover = false;
            this._stopCloseWatch();
        });

        this.actor.connect("enter-event", () => this._onEnter());
        this.actor.connect("leave-event", () => this._cancelOpen());

        this._ctxOpen = new PopupMenu.PopupIconMenuItem(T.open, "audio-input-microphone-symbolic", St.IconType.SYMBOLIC);
        this._ctxOpen.connect("activate", () => this._showWindow());
        this._applet_context_menu.addMenuItem(this._ctxOpen, 0);
        this._applet_context_menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem(), 1);

        // Tell MicDeck we are here, so it hides its own tray icon.
        this._ownId = Gio.bus_own_name(Gio.BusType.SESSION, APPLET_NAME, Gio.BusNameOwnerFlags.NONE,
            null, null, null);
        this._watchId = Gio.bus_watch_name(Gio.BusType.SESSION, BUS, Gio.BusNameWatcherFlags.NONE,
            () => this._connect(), () => this._disconnect());
        this._render();
    }

    // ---- D-Bus -------------------------------------------------------------

    // Proxy creation is asynchronous: if MicDeck goes away (or the applet is
    // removed) before it finishes, the cancellable drops the late callback.
    _connect() {
        this._cancelConnect();
        const cancellable = new Gio.Cancellable();
        this._connecting = cancellable;
        new MicDeckProxy(Gio.DBus.session, BUS, PATH, (proxy, error) => {
            if (cancellable.is_cancelled() || this._connecting !== cancellable) return;
            this._connecting = null;
            if (error) {
                global.logError("MicDeck applet: " + error);
                return;
            }
            this._dropProxy();
            this._proxy = proxy;
            this._signals = [
                proxy.connectSignal("StateChanged", (p, sender, [json]) => this._onState(json)),
                proxy.connectSignal("Level", (p, sender, [db]) => this._onLevel(db)),
            ];
            proxy.StateRemote((result, err) => {
                if (this._proxy === proxy && !err && result) this._onState(result[0]);
            });
        }, cancellable);
    }

    _cancelConnect() {
        if (this._connecting) this._connecting.cancel();
        this._connecting = null;
    }

    _dropProxy() {
        if (this._proxy) this._signals.forEach(id => this._proxy.disconnectSignal(id));
        this._signals = [];
        this._proxy = null;
    }

    _disconnect() {
        this._cancelConnect();
        this._dropProxy();
        this._state = null;
        this._render();
    }

    _call(method, ...args) {
        if (this._proxy) this._proxy[method + "Remote"](...args, () => {});
    }

    _showWindow() {
        if (this._proxy) this._call("ShowWindow");
        else this._launch();
        this.menu.close();
    }

    // Starts MicDeck when it is not running. The menu entry comes first: an
    // AppImage is not on PATH, but setup wrote micdeck.desktop pointing at
    // it; packages install MicDeck.desktop. The plain command is the last
    // resort (self-built or copied binary).
    _launch() {
        for (const id of ["micdeck.desktop", "MicDeck.desktop"]) {
            let info = null;
            try {
                info = Gio.DesktopAppInfo.new(id);
            } catch (e) {
                info = null;
            }
            if (!info) continue;
            try {
                info.launch([], null);
                return;
            } catch (e) {
                global.logError(`MicDeck applet: cannot start ${id}: ${e}`);
            }
        }
        try {
            GLib.spawn_command_line_async("micdeck");
        } catch (e) {
            global.logError("MicDeck applet: cannot start micdeck: " + e);
        }
    }

    _onState(json) {
        try {
            this._state = JSON.parse(json);
        } catch (e) {
            return;
        }
        if (this._state.dictation === "sent") {
            if (this._sentTimer) Mainloop.source_remove(this._sentTimer);
            this._sentTimer = Mainloop.timeout_add(SENT_SHOWN_MS, () => {
                this._sentTimer = 0;
                if (this._state && this._state.dictation === "sent") this._state.dictation = "idle";
                this._render();
                return false;
            });
        }
        this._render();
    }

    // ---- icon --------------------------------------------------------------

    _iconName() {
        const s = this._state;
        if (!s) return "off";
        if (s.dictation === "recording" || s.dictation === "sending" || s.dictation === "sent") return s.dictation;
        if (s.muted === true) return "muted";
        if (s.restarting) return "pending";
        if (s.receiverOff) return "off";
        return { ok: "ok", warn: "warn", error: "error", pending: "pending" }[s.level] || "off";
    }

    // Recording (dictation, or a program records from the DJI input): the
    // icon breathes instead of standing still.
    _recording() {
        const s = this._state;
        return !!s && s.muted !== true && (s.dictation === "recording" || !!s.capturing);
    }

    _updatePulse() {
        const want = this._recording();
        if (want === !!this._pulseTimer) return;
        const icon = this._applet_icon;
        if (!want) {
            Mainloop.source_remove(this._pulseTimer);
            this._pulseTimer = 0;
            if (icon) {
                icon.remove_all_transitions();
                icon.ease({ opacity: 255, duration: 200 });
            }
            return;
        }
        let dim = false;
        const step = () => {
            const target = this._applet_icon;
            if (target) {
                dim = !dim;
                target.ease({ opacity: dim ? 90 : 255, duration: PULSE_MS,
                    mode: Clutter.AnimationMode.EASE_IN_OUT_SINE });
            }
            return true;
        };
        step();
        this._pulseTimer = Mainloop.timeout_add(PULSE_MS, step);
    }

    _setIcon(name) {
        if (this._iconShown === name) return;
        this._iconShown = name;
        this.set_applet_icon_path(`${this._path}/icons/micdeck-${name}.png`);
        this._updateSpin();
    }

    // While loading, the spinner inside the ring turns (SPIN_FRAMES pictures).
    _updateSpin() {
        const want = this._iconShown === "pending";
        if (want === !!this._spinTimer) return;
        if (!want) {
            Mainloop.source_remove(this._spinTimer);
            this._spinTimer = 0;
            return;
        }
        let frame = 0;
        this._spinTimer = Mainloop.timeout_add(SPIN_MS, () => {
            frame = (frame + 1) % SPIN_FRAMES;
            this.set_applet_icon_path(`${this._path}/icons/micdeck-pending-${frame}.png`);
            return true;
        });
    }

    // ---- hover -------------------------------------------------------------

    _onEnter() {
        this._cancelOpen();
        if (this.menu.isOpen) return;
        this._openTimer = Mainloop.timeout_add(OPEN_DELAY_MS, () => {
            this._openTimer = 0;
            if (!this.menu.isOpen) {
                this._byHover = true;
                this.menu.open(true);
                this._startCloseWatch();
            }
            return false;
        });
    }

    _cancelOpen() {
        if (this._openTimer) Mainloop.source_remove(this._openTimer);
        this._openTimer = 0;
    }

    // The menu grabs the pointer while open, so enter/leave on the panel stop
    // arriving; watch the pointer position instead.
    _startCloseWatch() {
        this._stopCloseWatch();
        let outsideSince = 0;
        this._closeTimer = Mainloop.timeout_add(100, () => {
            if (!this.menu.isOpen || !this._byHover) {
                this._closeTimer = 0;
                return false;
            }
            const [x, y] = global.get_pointer();
            const inside = this._contains(this.actor, x, y) || this._contains(this.menu.actor, x, y);
            const now = GLib.get_monotonic_time() / 1000;
            if (inside) outsideSince = 0;
            else if (!outsideSince) outsideSince = now;
            else if (now - outsideSince >= CLOSE_DELAY_MS) {
                this._closeTimer = 0;
                this.menu.close(true);
                return false;
            }
            return true;
        });
    }

    _stopCloseWatch() {
        if (this._closeTimer) Mainloop.source_remove(this._closeTimer);
        this._closeTimer = 0;
    }

    _contains(actor, x, y) {
        if (!actor || !actor.mapped) return false;
        const [ax, ay] = actor.get_transformed_position();
        const [w, h] = actor.get_transformed_size();
        return x >= ax - 2 && x <= ax + w + 2 && y >= ay - 2 && y <= ay + h + 2;
    }

    on_applet_clicked() {
        // Hover shows the menu; a click opens MicDeck itself.
        this._cancelOpen();
        this._showWindow();
    }

    // ---- menu --------------------------------------------------------------

    _buildMenu() {
        this.menu.box.style = "min-width: 350px; padding: 4px 0;";

        // Header: picture, name, status line.
        // Own rows, not menu items: items share column widths with each other.
        const hbox = new St.BoxLayout({ style: "spacing: 12px; padding: 6px 14px 8px 14px;", x_expand: true });
        this._headIcon = new St.Icon({ icon_size: 44 });
        const headButton = new St.Button({ child: this._headIcon, style: "padding: 0; border-radius: 10px;",
            y_align: Clutter.ActorAlign.START });
        headButton.connect("clicked", () => this._showWindow());
        const text = new St.BoxLayout({ vertical: true, y_align: Clutter.ActorAlign.CENTER, x_expand: true, style: "width: 250px;" });
        const name = new St.Label({ text: "MicDeck", style: "font-weight: bold; font-size: 12pt;" });
        const line = new St.BoxLayout({ style: "spacing: 6px;" });
        this._dot = new St.Widget({ style: "border-radius: 4px; width: 8px; height: 8px;", y_align: Clutter.ActorAlign.CENTER });
        this._title = new St.Label({ text: "", style: "max-width: 236px;" });
        line.add_child(this._dot);
        line.add_child(this._title);
        this._detail = new St.Label({ text: "", style: "font-size: 8.5pt; color: rgba(255,255,255,0.6); width: 250px;" });
        this._detail.clutter_text.line_wrap = true;
        this._detail.clutter_text.ellipsize = 0;
        text.add_child(name);
        text.add_child(line);
        text.add_child(this._detail);
        const gear = new St.Button({ style_class: "panel-button", style: "padding: 4px; border-radius: 6px;",
            child: new St.Icon({ icon_name: "emblem-system-symbolic", icon_type: St.IconType.SYMBOLIC, icon_size: 18 }),
            y_align: Clutter.ActorAlign.START });
        gear.connect("clicked", () => this._showWindow());
        hbox.add_child(headButton);
        hbox.add_child(text);
        hbox.add_child(gear);
        this.menu.box.add_child(hbox);
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // Live level: the dB value (green, yellow when loud), segments
        // green → yellow → red, then the microphone's battery.
        const lbox = new St.BoxLayout({ style: "spacing: 6px; padding: 6px 14px;", x_expand: true });
        this._levelItem = { actor: lbox };
        this._dbLabel = new St.Label({ text: "", y_align: Clutter.ActorAlign.CENTER, style: "margin-right: 4px;" });
        const segs = new St.BoxLayout({ style: "spacing: 2px;", y_align: Clutter.ActorAlign.CENTER });
        this._segs = [];
        for (let i = 0; i < SEGMENTS; i++) {
            const seg = new St.Widget({ style: `border-radius: 2px; width: ${SEGMENT_W}px; height: 16px;` });
            segs.add_child(seg);
            this._segs.push(seg);
        }
        lbox.add_child(this._dbLabel);
        lbox.add_child(segs);

        // Battery right after the level, in the level's green: a body that
        // fills with the charge, plus the small tip.
        this._battery = new St.BoxLayout({ style: "spacing: 0;", y_align: Clutter.ActorAlign.CENTER });
        this._batteryBody = new St.Widget({ layout_manager: new Clutter.BinLayout(),
            style: `width: ${BATTERY_W}px; height: 16px; border-radius: 2px; background-color: rgba(255,255,255,0.12);` });
        this._batteryFill = new St.Widget({ x_align: Clutter.ActorAlign.START, y_expand: true, x_expand: true });
        this._batteryText = new St.Label({ text: "", x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
            x_expand: true, style: "font-size: 8pt; font-weight: bold; color: #ffffff;" });
        this._batteryBody.add_child(this._batteryFill);
        this._batteryBody.add_child(this._batteryText);
        this._battery.add_child(this._batteryBody);
        this._battery.add_child(new St.Widget({ y_align: Clutter.ActorAlign.CENTER,
            style: "width: 3px; height: 7px; border-radius: 0 2px 2px 0; background-color: rgba(255,255,255,0.12);" }));
        lbox.add_child(this._battery);
        this.menu.box.add_child(lbox);
        this._paintLevel(null);

        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        // Only while MicDeck is not running.
        this._start = new PopupMenu.PopupIconMenuItem(T.start, "media-playback-start-symbolic", St.IconType.SYMBOLIC);
        this._start.connect("activate", () => this._showWindow());
        this.menu.addMenuItem(this._start);

        this._mute = new PopupMenu.PopupSwitchMenuItem(T.mute, false);
        this._mute.connect("toggled", (item, on) => this._call("SetMuted", on));
        this.menu.addMenuItem(this._mute);
        this._dockDictation = new PopupMenu.PopupSwitchMenuItem(T.dockDictation, false);
        this._dockDictation.connect("toggled", (item, on) => this._call("SetAppSetting", "dockDictation", on));
        this.menu.addMenuItem(this._dockDictation);
        this._dockMute = new PopupMenu.PopupSwitchMenuItem(T.dockMute, false);
        this._dockMute.connect("toggled", (item, on) => this._call("SetAppSetting", "dockMute", on));
        this.menu.addMenuItem(this._dockMute);

        this._restart = new PopupMenu.PopupIconMenuItem(T.restart, "view-refresh-symbolic", St.IconType.SYMBOLIC);
        this._restart.connect("activate", () => this._call("RestartReceiver"));
        this.menu.addMenuItem(this._restart);

        // Audio input: opens a list of every input; the dot marks the
        // default, a click makes another one the default.
        this._input = new PopupMenu.PopupSubMenuMenuItem(T.input);
        this._inputValue = new St.Label({ text: "", y_align: Clutter.ActorAlign.CENTER,
            style: "color: rgba(255,255,255,0.6); max-width: 170px; margin-right: 6px;" });
        // Between the label and the arrow.
        this._input.addActor(this._inputValue, { position: 1, expand: true, align: St.Align.END });
        this._inputKey = "";
        this.menu.addMenuItem(this._input);
    }

    // Rebuilds the input list only when it changed, so an open list does
    // not flicker with every state update.
    _renderInputs(s) {
        const inputs = s.inputs || [];
        const key = JSON.stringify([inputs, s.inputName || null]);
        if (key === this._inputKey) return;
        this._inputKey = key;
        this._input.menu.removeAll();
        for (const input of inputs) {
            const item = new PopupMenu.PopupMenuItem(input.dji ? `${input.label} · DJI` : input.label);
            item.setOrnament(PopupMenu.OrnamentType.DOT, input.name === s.inputName);
            item.connect("activate", () => this._call("SetDefaultInput", input.name));
            this._input.menu.addMenuItem(item);
        }
    }

    _render() {
        const s = this._state;
        if (s && TEXT[s.lang] && TEXT[s.lang] !== T) {
            T = TEXT[s.lang];
            this._ctxOpen.label.text = T.open;
            this._start.label.text = T.start;
            this._mute.label.text = T.mute;
            this._dockDictation.label.text = T.dockDictation;
            this._dockMute.label.text = T.dockMute;
            this._restart.label.text = T.restart;
            this._input.label.text = T.input;
        }
        const icon = this._iconName();
        this._setIcon(icon);
        this._updatePulse();
        this._headIcon.gicon = Gio.FileIcon.new(Gio.File.new_for_path(`${this._path}/icons/micdeck-${icon}.png`));

        const running = !!this._proxy;
        let title, detail, color;
        if (!running || !s) {
            title = T.notRunning;
            detail = "";
            color = COLORS.off;
        } else {
            title = { recording: T.recording, sending: T.sending, sent: T.sent }[s.dictation]
                || (s.muted ? T.muted : s.title);
            if (s.simulated) title = `${T.demo}: ${title}`;
            detail = s.dictation === "idle" || !s.dictation ? s.detail : "";
            color = s.muted ? COLORS.error : (COLORS[s.level] || COLORS.off);
        }
        this._title.text = title;
        this._detail.text = detail || "";
        this._detail.visible = !!detail;
        this._dot.style = `border-radius: 4px; width: 8px; height: 8px; background-color: ${color};`;

        this._levelItem.actor.visible = running && !!s && s.receiver;
        if (!running || !s || s.muted) this._paintLevel(null);
        this._paintBattery(running && s ? s.battery : null);

        const have = running && !!s;
        this._start.actor.visible = !running;
        this._mute.actor.visible = have;
        this._dockDictation.actor.visible = have;
        this._dockMute.actor.visible = have;
        this._restart.actor.visible = have && s.receiver;
        this._input.actor.visible = have && (s.inputs || []).length > 0;
        if (have) {
            this._mute.setToggleState(s.muted === true);
            this._mute.setSensitive(s.muted !== null && s.muted !== undefined);
            this._dockDictation.setToggleState(!!s.dockDictation);
            this._dockMute.setToggleState(!!s.dockMute);
            this._inputValue.text = s.input || "";
            this._renderInputs(s);
        }
    }

    _onLevel(db) {
        if (!this.menu.isOpen || !this._state || this._state.muted) return;
        this._paintLevel(db);
    }

    _paintLevel(db) {
        const lit = db == null ? 0 : Math.round(Math.max(0, Math.min(1, (db - FLOOR_DB) / -FLOOR_DB)) * SEGMENTS);
        this._segs.forEach((seg, i) => {
            const share = (i + 1) / SEGMENTS;
            const on = share <= 0.6 ? COLORS.ok : share <= 0.85 ? COLORS.warn : COLORS.error;
            const color = i < lit ? on : "rgba(255,255,255,0.12)";
            seg.style = `border-radius: 2px; width: ${SEGMENT_W}px; height: 16px; background-color: ${color};`;
        });
        const silent = db == null || db <= -119;
        const color = silent ? "rgba(255,255,255,0.45)" : db > LOUD_DB ? COLORS.warn : COLORS.ok;
        this._dbLabel.text = silent ? "– dB" : `${Math.round(db)} dB`.replace("-", "\u2212");
        this._dbLabel.style = `min-width: 54px; font-weight: bold; font-feature-settings: 'tnum'; color: ${color};`;
    }

    // The microphone's battery (the device reports six bars, no percent).
    _paintBattery(battery) {
        this._battery.visible = !!battery;
        if (!battery) return;
        const share = Math.max(0, Math.min(1, battery.bars / BATTERY_BARS));
        const color = battery.low && !battery.charging ? COLORS.error : COLORS.ok;
        const width = Math.round(share * BATTERY_W);
        this._batteryFill.style = `border-radius: 2px; width: ${width}px; background-color: ${color};`;
        this._batteryText.text = `${Math.round(share * 100)} %`;
    }

    on_applet_removed_from_panel() {
        this._cancelOpen();
        this._stopCloseWatch();
        if (this._sentTimer) Mainloop.source_remove(this._sentTimer);
        this._sentTimer = 0;
        if (this._pulseTimer) Mainloop.source_remove(this._pulseTimer);
        this._pulseTimer = 0;
        if (this._spinTimer) Mainloop.source_remove(this._spinTimer);
        this._spinTimer = 0;
        if (this._watchId) Gio.bus_unwatch_name(this._watchId);
        this._watchId = 0;
        if (this._ownId) Gio.bus_unown_name(this._ownId);
        this._ownId = 0;
        this._cancelConnect();
        this._dropProxy();
        this._state = null;
        this.menu.destroy();
    }
}

function main(metadata, orientation, panelHeight, instanceId) {
    return new MicDeckApplet(metadata, orientation, panelHeight, instanceId);
}
