//! Turning other programs down while somebody speaks in a call or voice app:
//! who speaks, how far down, what it was before. No Windows in here, so it can
//! be tested with made-up audio sessions; `ducker` runs it on the real ones.
//!
//! The same rules as in Kopfhörerpegel, which does this too and always goes
//! first (see `ducker`).

use std::collections::BTreeMap;

/// Programs whose sound is speech (names without `.exe`).
const VOICE_APPS: [&str; 15] = [
    "claude", "ms-teams", "teams", "msteams", "zoom", "discord", "skype", "slack", "webex", "ciscocollabhost",
    "whatsapp", "signal", "telegram", "facetime", "phoneexperiencehost",
];
/// Mixers carry the voice themselves, the others only listen or belong to us.
const UNTOUCHED: [&str; 7] =
    ["wavelink", "elgatowavelink", "voicemeeter", "steelseriessonar", "huesync", "kopfhoererpegel", "micdeck"];

/// Louder than this counts as speaking.
const THRESHOLD: f32 = 0.012;
/// Seconds: how long a pause keeps the others down, and the way down and up.
const HOLD: f64 = 1.4;
const DOWN: f64 = 0.25;
const UP: f64 = 1.6;
/// Seconds between two steps while anything moves.
pub const STEP: f64 = 0.04;
/// The most it can turn down, in dB.
pub const DEEPEST: f64 = -40.0;

pub fn is_voice_app(process: &str) -> bool {
    VOICE_APPS.iter().any(|a| a.eq_ignore_ascii_case(process))
}

fn is_untouched(process: &str) -> bool {
    let process = process.to_lowercase();
    UNTOUCHED.iter().any(|a| process.starts_with(a))
}

/// An audio session of a program.
pub trait Session {
    /// This session, until it ends.
    fn key(&self) -> &str;
    /// The program: its next session has the same one.
    fn app(&self) -> &str;
    fn process(&self) -> &str;
    fn is_voice(&self) -> bool;
    fn is_system(&self) -> bool;
    fn peak(&self) -> Option<f32>;
    fn volume(&self) -> Option<f32>;
    fn set_volume(&self, volume: f32);

    fn speaks(&self) -> bool {
        self.is_voice() && self.peak().is_some_and(|p| p > THRESHOLD)
    }

    fn may_be_turned_down(&self) -> bool {
        !self.is_voice() && !self.is_system() && !is_untouched(self.process())
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Lowered {
    app: String,
    original: f32,
    last_set: f32,
}

/// Ended (or left behind by a crash) while turned down. Windows remembers the
/// low volume for the program's next session.
#[derive(Debug, Clone, PartialEq)]
struct Owed {
    key: String,
    app: String,
    original: f32,
}

#[derive(Default)]
pub struct Duck {
    lowered: BTreeMap<String, Lowered>,
    owed: Vec<Owed>,
    /// Where the others are right now, 0 = normal.
    db: f64,
    last_speech: Option<f64>,
    changed: bool,
}

impl Duck {
    /// Nothing is turned down and nothing is owed.
    pub fn at_rest(&self) -> bool {
        self.lowered.is_empty() && self.owed.is_empty()
    }

    pub fn is_lowering(&self) -> bool {
        !self.lowered.is_empty()
    }

    /// Whether what `to_text` writes has changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    fn speaking(&self, now: f64) -> bool {
        self.last_speech.is_some_and(|t| now - t < HOLD)
    }

    /// Notes every session the next step will turn down with the volume it has
    /// now. Changes nothing yet: the note has to be on disk first.
    pub fn prepare(&mut self, now: f64, amount: f64, sessions: &[&dyn Session]) {
        if sessions.iter().any(|s| s.speaks()) {
            self.last_speech = Some(now);
        }
        if amount >= 0.0 || !self.speaking(now) {
            return;
        }
        for s in sessions.iter().filter(|s| s.may_be_turned_down()) {
            if !self.lowered.contains_key(s.key())
                && let Some(volume) = s.volume()
            {
                self.lowered.insert(s.key().into(), Lowered { app: s.app().into(), original: volume, last_set: volume });
                self.changed = true;
            }
        }
    }

    /// One step of `STEP` seconds after `prepare`. `amount` in dB, 0 = off.
    pub fn step(&mut self, now: f64, amount: f64, sessions: &[&dyn Session]) {
        let goal = if amount < 0.0 && self.speaking(now) { amount } else { 0.0 };
        let span = if amount < 0.0 { amount } else { DEEPEST }.abs().max(3.0);
        if self.db > goal {
            self.db = goal.max(self.db - span * STEP / DOWN);
        } else if self.db < goal {
            self.db = goal.min(self.db + span * STEP / UP);
        }
        self.apply(sessions);
    }

    /// Everything back to what it was, at once.
    pub fn restore(&mut self, sessions: &[&dyn Session]) {
        self.db = 0.0;
        self.last_speech = None;
        self.apply(sessions);
    }

    fn apply(&mut self, sessions: &[&dyn Session]) {
        let factor = 10f64.powf(self.db / 20.0) as f32;
        for s in sessions {
            let Some(l) = self.lowered.get_mut(s.key()) else { continue };
            let Some(volume) = s.volume() else { continue };
            // Changed by the user meanwhile: that is the new normal, seen from
            // where the last step had put it.
            if (volume - l.last_set).abs() > 0.015 {
                let last_factor = if l.original > 0.0 { l.last_set / l.original } else { 1.0 };
                l.original = if last_factor > 0.001 { (volume / last_factor).min(1.0) } else { volume };
                self.changed = true;
            }
            let wanted = if self.db >= 0.0 { l.original } else { (l.original * factor).clamp(0.0, 1.0) };
            if (wanted - volume).abs() > 0.0005 {
                s.set_volume(wanted);
            }
            l.last_set = wanted;
            if self.db >= 0.0 {
                self.lowered.remove(s.key());
                self.changed = true;
            }
        }
    }

    /// This session is gone.
    pub fn ended(&mut self, key: &str) {
        if let Some(l) = self.lowered.remove(key) {
            self.owed.push(Owed { key: key.into(), app: l.app, original: l.original });
            self.changed = true;
        }
    }

    /// Gives sessions their volume back that an earlier run or an ended
    /// session left low: the same session, else the same program. Only if it
    /// is still low, and not lower than turning down can have made it.
    pub fn settle(&mut self, sessions: &[&dyn Session]) {
        let deepest = 10f64.powf(DEEPEST / 20.0) as f32;
        for o in std::mem::take(&mut self.owed) {
            let session = sessions
                .iter()
                .find(|s| s.key() == o.key)
                .or_else(|| sessions.iter().find(|s| s.app() == o.app && !self.lowered.contains_key(s.key())));
            let Some((s, volume)) = session.and_then(|s| Some((s, s.volume()?))) else {
                self.owed.push(o);
                continue;
            };
            if volume < o.original - 0.003 && volume >= o.original * deepest - 0.003 {
                s.set_volume(o.original);
            }
            self.changed = true;
        }
    }

    /// What has to survive a crash: one line per volume.
    pub fn to_text(&self) -> String {
        let lowered = self.lowered.iter().map(|(key, l)| (key, &l.app, l.original));
        let owed = self.owed.iter().map(|o| (&o.key, &o.app, o.original));
        lowered.chain(owed).map(|(key, app, original)| format!("{key}\t{app}\t{original}\n")).collect()
    }

    /// Reads `to_text`; lines it can't read are left out.
    pub fn from_text(text: &str) -> Self {
        let mut owed: Vec<Owed> = text
            .lines()
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let (key, app) = (fields.next()?.to_string(), fields.next()?.to_string());
                let original = fields.next()?.trim().parse().ok().filter(|v| (0.0..=1.0).contains(v))?;
                Some(Owed { key, app, original })
            })
            .collect();
        owed.drain(..owed.len().saturating_sub(50));
        Self { owed, ..Self::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Fake {
        key: String,
        process: &'static str,
        peak: Cell<f32>,
        volume: Cell<f32>,
        sets: Cell<u32>,
    }

    impl Fake {
        fn new(process: &'static str, volume: f32) -> Self {
            Self {
                key: format!("session-{process}"),
                process,
                peak: Cell::new(0.0),
                volume: Cell::new(volume),
                sets: Cell::new(0),
            }
        }
    }

    impl Session for Fake {
        fn key(&self) -> &str {
            &self.key
        }
        fn app(&self) -> &str {
            self.process
        }
        fn process(&self) -> &str {
            self.process
        }
        fn is_voice(&self) -> bool {
            is_voice_app(self.process)
        }
        fn is_system(&self) -> bool {
            self.process.is_empty()
        }
        fn peak(&self) -> Option<f32> {
            Some(self.peak.get())
        }
        fn volume(&self) -> Option<f32> {
            Some(self.volume.get())
        }
        fn set_volume(&self, volume: f32) {
            self.volume.set(volume);
            self.sets.set(self.sets.get() + 1);
        }
    }

    fn run(duck: &mut Duck, now: &mut f64, seconds: f64, amount: f64, sessions: &[&dyn Session]) {
        for _ in 0..(seconds / STEP).round() as u32 {
            duck.prepare(*now, amount, sessions);
            duck.step(*now, amount, sessions);
            *now += STEP;
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn music_goes_down_while_somebody_speaks_and_comes_back() {
        let (voice, music) = (Fake::new("Claude", 1.0), Fake::new("chrome", 0.8));
        let (mixer, own, system) = (Fake::new("WaveLink", 1.0), Fake::new("micdeck", 1.0), Fake::new("", 1.0));
        let all: [&dyn Session; 5] = [&voice, &music, &mixer, &own, &system];
        let (mut duck, mut now) = (Duck::default(), 0.0);
        run(&mut duck, &mut now, 2.0, -24.0, &all);
        assert_eq!((music.volume.get(), music.sets.get()), (0.8, 0), "nobody speaks: nothing is touched");
        assert!(duck.at_rest());
        voice.peak.set(0.5);
        run(&mut duck, &mut now, 0.32, -24.0, &all);
        assert!(near(music.volume.get(), 0.8 * 0.0631), "{}", music.volume.get());
        assert_eq!([&voice, &mixer, &own, &system].map(|s| s.sets.get()), [0; 4]);
        voice.peak.set(0.0);
        run(&mut duck, &mut now, 1.2, -24.0, &all);
        assert!(music.volume.get() < 0.06, "stays down for a pause between two sentences");
        run(&mut duck, &mut now, 2.2, -24.0, &all);
        assert!(near(music.volume.get(), 0.8) && duck.at_rest());
    }

    #[test]
    fn a_volume_the_user_changes_meanwhile_is_kept() {
        let (voice, music) = (Fake::new("discord", 1.0), Fake::new("spotify", 1.0));
        let all: [&dyn Session; 2] = [&voice, &music];
        let (mut duck, mut now) = (Duck::default(), 0.0);
        voice.peak.set(0.5);
        run(&mut duck, &mut now, 1.0, -12.0, &all);
        music.volume.set(0.125);
        run(&mut duck, &mut now, 0.2, -12.0, &all);
        voice.peak.set(0.0);
        run(&mut duck, &mut now, 4.0, -12.0, &all);
        assert!((music.volume.get() - 0.498).abs() < 0.01, "{}", music.volume.get());
    }

    #[test]
    fn a_volume_changed_on_the_way_back_up_is_kept() {
        let (voice, music) = (Fake::new("discord", 1.0), Fake::new("spotify", 0.5));
        let all: [&dyn Session; 2] = [&voice, &music];
        let (mut duck, mut now) = (Duck::default(), 0.0);
        voice.peak.set(0.5);
        run(&mut duck, &mut now, 1.0, -40.0, &all);
        voice.peak.set(0.0);
        run(&mut duck, &mut now, 1.4 + 0.8, -40.0, &all);
        let halfway = music.volume.get();
        assert!(halfway > 0.01 && halfway < 0.4, "{halfway}");
        music.volume.set(halfway * 1.5);
        run(&mut duck, &mut now, 3.0, -40.0, &all);
        assert!((music.volume.get() - 0.75).abs() < 0.01, "{}", music.volume.get());
    }

    #[test]
    fn handing_over_and_switching_off_bring_everything_back() {
        let (voice, music) = (Fake::new("zoom", 1.0), Fake::new("vlc", 0.7));
        let all: [&dyn Session; 2] = [&voice, &music];
        let (mut duck, mut now) = (Duck::default(), 0.0);
        voice.peak.set(0.5);
        run(&mut duck, &mut now, 1.0, -30.0, &all);
        duck.restore(&all);
        assert!(near(music.volume.get(), 0.7) && duck.at_rest(), "at once");
        run(&mut duck, &mut now, 1.0, -30.0, &all);
        assert!(music.volume.get() < 0.03);
        run(&mut duck, &mut now, 1.7, 0.0, &all);
        assert!(near(music.volume.get(), 0.7) && duck.at_rest(), "even though somebody still speaks");
    }

    #[test]
    fn volumes_left_low_are_given_back() {
        let (voice, music) = (Fake::new("claude", 1.0), Fake::new("vlc", 0.7));
        let all: [&dyn Session; 2] = [&voice, &music];
        let (mut duck, mut now) = (Duck::default(), 0.0);
        voice.peak.set(0.5);
        duck.prepare(now, -24.0, &all);
        assert!(duck.take_changed() && music.sets.get() == 0, "noted before anything changes");
        run(&mut duck, &mut now, 1.0, -24.0, &all);
        let (file, low) = (duck.to_text(), music.volume.get());
        assert_eq!(file, "session-vlc\tvlc\t0.7\n");
        // A crash: the next run reads the file.
        let mut next = Duck::from_text(&file);
        next.settle(&all);
        assert!(music.volume.get() == 0.7 && next.at_rest());
        // The player ended while it was low; its next session starts low.
        music.volume.set(low);
        duck.ended("session-vlc");
        assert_eq!(duck.to_text(), file);
        let again = Fake { key: "session-new".into(), ..Fake::new("vlc", low) };
        duck.settle(&[&again]);
        assert!(again.volume.get() == 0.7 && duck.at_rest());
        // Turned down this far by hand: stays.
        let mut next = Duck::from_text("x\tvlc\t0.7\nbroken\ny\tvlc\t7\n");
        let quiet = Fake::new("vlc", 0.001);
        next.settle(&[&quiet]);
        assert!(quiet.volume.get() == 0.001 && next.at_rest());
    }
}
