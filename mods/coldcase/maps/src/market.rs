//! Krampus Market (C# KrampusMarketWorld): a lights sabotage does not fall all at once, the bell of the clock tower strikes once per
//! living player and takes the light of one more at every stroke, in an order everybody works out the same way.
use atlas_base::prelude::*;
use atlas_base::sabotage;
use cc_base::SEASON;
use common::assets::{self, Pcm};

const FIRST_STROKE: f32 = 0.8;
const WHOLE_ROW: f32 = 8.0;
const GAP: (f32, f32) = (0.5, 1.2);

#[derive(Default)]
struct State { on: bool, started: f32, gap: f32, count: usize, struck: usize, slot: Option<usize>, out: bool }
static S: MainCell<RefCell<State>> = MainCell::new(RefCell::new(State { on: false, started: 0.0, gap: 0.0, count: 0, struck: 0, slot: None, out: false }));

static F: Feature = Feature::new("krampus market", |d| d.key == crate::maps::MARKET, || *S.borrow_mut() = State::default(), || *S.borrow_mut() = State::default());
pub fn start() { place::add(&F) }

every_frame! { TICK; while { F.live() } {
    let sys = sabotage::system::<SwitchSystem>(SystemTypes::Electrical);
    let Some(sys) = sys.filter(|s| s.ActualSwitches() != s.ExpectedSwitches()) else { S.borrow_mut().on = false; return };
    if !S.borrow().on { begin(sys); }
    let due = {
        let s = S.borrow();
        let t = engine::time() - s.started;
        if t < FIRST_STROKE { 0 } else { s.count.min(1 + ((t - FIRST_STROKE) / s.gap) as usize) }
    };
    loop {
        let (n, mine) = { let s = S.borrow(); (s.struck, s.slot == Some(s.struck)) };
        if n >= due { break; }
        if mine { S.borrow_mut().out = true; sys.set_Value(0); }
        bell(if mine { 0.9 } else { 0.45 });
        S.borrow_mut().struck += 1;
    }
    // Until the own stroke the light stays on: the game lowers the value a little every tick, this puts it back. After it the value stays
    // down: every switch somebody flips sends the host's value along, and a host whose own stroke is still to come would light this client
    // up again for a moment.
    let (slot, out) = { let s = S.borrow(); (s.slot.is_some(), s.out) };
    if slot { sys.set_Value(if out { 0 } else { 255 }); }
} }

fn begin(sys: SwitchSystem) {
    let seed = (sys.ActualSwitches() ^ sys.ExpectedSwitches()) as i32;
    let mut row: Vec<(i32, u8)> = now::players().into_iter().filter(|p| p.Data().live().is_some_and(|d| !d.IsDead() && !d.Disconnected()))
        .map(|p| { let id = p.PlayerId(); ((id as i32 * 37 + seed * 11) % 251, id) }).collect();
    row.sort_unstable();
    let count = row.len();
    let gap = (WHOLE_ROW / count.max(1) as f32).clamp(GAP.0, GAP.1);
    let slot = now::me().and_then(|me| { let id = me.PlayerId(); row.iter().position(|r| r.1 == id) });
    info!("[ColdCase/Krampus] lights sabotage: {count} stroke(s), one every {gap:.2} s, own stroke {}", slot.map_or("none".into(), |s| (s + 1).to_string()));
    *S.borrow_mut() = State { on: true, started: engine::time(), gap, count, struck: 0, slot, out: false };
}

/// The recording of the package, otherwise a bell worked out here.
fn bell(volume: f32) {
    let cue = SEASON.cue("krampus_bell");
    if !cue.broken() && cue.get().alive() { return cue.play(volume); }
    static MADE: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    if !MADE.get().alive() { MADE.set(assets::clip("coldcase_krampus_bell", &tower_bell())); }
    assets::play(MADE.get(), volume);
}
/// The partial tones of a tower bell (hum, prime, third, fifth, octave and two high ones), the high ones die away faster.
fn tower_bell() -> Pcm {
    const PARTIALS: [(f32, f32, f32); 7] = [(0.5, 0.55, 0.9), (1.0, 1.0, 1.3), (1.19, 0.7, 1.8), (1.5, 0.5, 2.4), (2.0, 0.6, 3.2), (2.76, 0.3, 5.0), (4.07, 0.18, 7.0)];
    const RATE: u32 = 24000;
    const F0: f32 = 196.0;
    const SECONDS: f32 = 2.6;
    let mut samples: Vec<f32> = (0..(RATE as f32 * SECONDS) as usize).map(|i| {
        let t = i as f32 / RATE as f32;
        let v: f32 = PARTIALS.iter().map(|(ratio, amp, decay)| amp * (-decay * t).exp() * (core::f32::consts::TAU * F0 * ratio * t).sin()).sum();
        // struck without a click, ends without a cut
        v * (t / 0.004).clamp(0.0, 1.0) * ((SECONDS - t) / 0.2).clamp(0.0, 1.0)
    }).collect();
    let peak = samples.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    if peak > 0.0 { for v in &mut samples { *v *= 0.8 / peak; } }
    Pcm { samples, channels: 1, rate: RATE }
}
