//! The seven crises: where they happen, what one repairs, what they are called.
use crate::tools::*;
use atlas_base::prelude::*;
use link::{Strain, Words};

/// `ShipStatus` of the game, as the options count its maps. 3 is the mirrored Skeld: no crisis has places there.
pub const SKELD: u8 = 0;
pub const MIRA: u8 = 1;
pub const POLUS: u8 = 2;
pub const AIRSHIP: u8 = 4;
pub const FUNGLE: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fx { Engine, Meteor, Blizzard, Lava, Turbulence, Blackout, Comms }
pub struct Place { pub map: u8, /** of the button on the overview */ pub button: Vector2, pub stations: &'static [Vector2] }
/// One station: its repair game, the word on the use button, the hint above it.
pub struct Work { pub game: &'static str, pub verb: &'static str, pub hint: &'static str }
pub struct Kind {
    /// 1 to 7, part of the messages; option 1720 + id.
    pub id: u8, pub key: &'static str, pub title: &'static str, pub alarm: alarm::Alarm, pub replaces: SystemTypes, pub icon: &'static str, pub fx: Fx, pub start: Option<&'static Cue>,
    /// Until it is lost. 0: it only annoys, nobody dies of it.
    pub seconds: f32,
    /// Of the camera, half of it in the beginning.
    pub shake: f32, pub works: &'static [Work], pub places: &'static [Place], pub strain: Strain,
}
impl Kind {
    pub fn critical(&self) -> bool { self.seconds > 0.0 }
    pub fn on(&self, map: u8) -> Option<&'static Place> { self.places.iter().find(|p| p.map == map) }
}
macro_rules! kinds { ($($id:literal $key:literal $title:literal replaces $sys:ident, $bar:literal $art:literal $fx:ident $start:expr, $seconds:literal s, shakes $shake:literal,
    [$($game:literal $verb:literal $hint:literal $words:literal),*] [$($map:ident $button:expr => $($at:expr),*;)*])*) => {
    pub static KINDS: [Kind; 7] = [$(Kind {
        id: $id, key: $key, title: $title, alarm: alarm::Alarm::new(concat!("vcrisis_", $art), $title), replaces: SystemTypes::$sys, icon: concat!("icon_vc_", $art, ".png"), fx: Fx::$fx, start: $start, seconds: $seconds, shake: $shake,
        works: &[$(Work { game: $game, verb: $verb, hint: $hint }),*], places: &[$(Place { map: $map, button: $button, stations: &[$($at),*] }),*],
        strain: { const T: &[&str] = &[$($words),*]; const fn w(title: &'static str) -> Words { Words { title, gauge: "", says: [""; 4] } }
            Strain { bar: $bar, lever: w(T[0]), crank: w(T[T.len() - 1]), panel: Some(concat!("task_vc_", $art, "_panel.png")), art: $art, needle: (0.0, 100.0) } },
    }),*];
}; }
// Two stations: one player alone only stops it, two at the same time repair it. One station: one player is enough
kinds! {
    1 "SkeldEngineFailure" "Engine Failure" replaces Reactor, "STALL" "engine" Engine Some(&RUSH), 45.0 s, shakes 0.025,
        ["vcspark" "IGNITE" "REFIRE THE ENGINE" "TIME THE IGNITION", "vcleaks" "SEAL" "SEAL THE FUEL LINE" "HOLD THE FUEL LEAKS SHUT"]
        [SKELD v2(-18.4, -6.9) => v2(-16.6, -0.3), v2(-16.6, -12.5);]
    2 "SkeldMeteorShower" "Meteor Shower" replaces Reactor, "HULL DAMAGE" "meteor" Meteor Some(&BOOM), 45.0 s, shakes 0.02,
        ["vcturret" "FIRE" "MAN THE GUNS" "SHOOT DOWN THE METEORS", "vcshield" "SHIELD" "STEER THE SHIELD" "TURN THE SHIELD INTO THE IMPACTS"]
        [SKELD v2(10.6, -4.2) => v2(10.3, 0.2), v2(7.7, -11.3);]
    3 "PolusBlizzard" "Blizzard" replaces Laboratory, "STORM" "blizzard" Blizzard Some(&RUSH), 50.0 s, shakes 0.0,
        ["vcvane" "STABILIZE" "HOLD THE WEATHER VANE" "HOLD THE VANE AGAINST THE STORM", "vcheater" "DEFROST" "DEFROST THE HEATER" "RUB THE ICE OFF THE HEATER"]
        [POLUS v2(21.5, -8.2) => v2(30.85, -12.2), v2(13.5, -7.5);]
    4 "PolusLavaFlood" "Lava Flood" replaces Laboratory, "LAVA" "lava" Lava Some(&BOOM), 45.0 s, shakes 0.012,
        ["vcvalves" "VENT" "VENT THE COOLANT PIPES" "KEEP THE PIPES BELOW THE RED LINE", "vchose" "SPRAY" "HOSE DOWN THE EMBERS" "HOSE DOWN THE EMBERS"]
        [POLUS v2(25.0, -21.2) => v2(31.9, -16.0), v2(2.4, -23.0);]
    5 "AirshipTurbulence" "Turbulence" replaces HeliSabotage, "TILT" "turb" Turbulence Some(&RUSH), 45.0 s, shakes 0.05,
        ["vclevel" "TRIM" "TRIM THE BALLAST" "SHIFT THE BALLAST TO LEVEL THE SHIP", "vcrope" "WINCH" "WINCH THE COUNTERWEIGHT" "KEEP THE CABLE TENSION IN THE GREEN"]
        [AIRSHIP v2(24.2, -1.2) => v2(36.9, 0.2), v2(5.0, 7.3);]
    6 "FlashlightBlackout" "Blackout" replaces Electrical, "POWER" "blackout" Blackout None, 0.0 s, shakes 0.0,
        ["vcfuses" "RESTORE" "RESET THE BREAKERS" "RESET THE TRIPPED BREAKERS"]
        [SKELD v2(-7.2, -12.4) => v2(-9.8, -9.9); MIRA v2(16.4, 19.6) => v2(14.8, 21.38); POLUS v2(7.6, -12.8) => v2(9.72, -11.09); AIRSHIP v2(14.2, -10.4) => v2(13.92, 6.43); FUNGLE v2(-1.6, 5.6) => v2(-8.7, 1.4);]
    7 "CommsChaos" "Comms Chaos" replaces Comms, "SIGNAL NOISE" "comms" Comms None, 0.0 s, shakes 0.0,
        ["vcwave" "RETUNE" "RETUNE THE ANTENNA" "MATCH THE CARRIER WAVE"]
        [SKELD v2(6.6, -16.6) => v2(4.2, -17.1); MIRA v2(13.0, 4.0) => v2(14.93, 5.65); POLUS v2(14.8, -17.6) => v2(13.68, -15.62); AIRSHIP v2(-11.4, 1.0) => v2(-14.22, 2.79); FUNGLE v2(20.6, 11.6) => v2(24.95, 13.95);]
}
pub fn find(id: u8) -> Option<&'static Kind> { KINDS.iter().find(|k| k.id == id) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_table_fits_together() {
        for (i, k) in KINDS.iter().enumerate() {
            assert_eq!(k.id as usize, i + 1);
            assert_eq!((options::CRISES[i].key, options::CRISES[i].title), (k.key, k.title));
            assert_eq!(k.works.len(), if k.critical() { 2 } else { 1 });
            assert!(!k.places.is_empty() && k.places.iter().all(|p| p.stations.len() == k.works.len()), "{}", k.key);
            assert!(crate::GAMES.iter().filter(|g| k.works.iter().any(|w| w.game == g.0) && g.1 == k.title.to_uppercase()).count() == k.works.len(), "{}", k.key);
        }
        for m in [SKELD, MIRA, POLUS, AIRSHIP, FUNGLE] { assert_eq!(KINDS.iter().filter(|k| k.on(m).is_some()).count(), match m { SKELD | POLUS => 4, AIRSHIP => 3, _ => 2 }); }
    }
}
