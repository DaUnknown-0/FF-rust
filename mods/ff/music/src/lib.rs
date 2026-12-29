//! Package `music` of TOR - Forgotten Fixes: the player's own music in draft, menus, lobby, meetings and reactor meltdowns, the
//! trailer and the intro film, and small repairs around sounds and the end of the Role Draft.
#![allow(non_upper_case_globals)]
mod catalog;
pub mod clips;
mod decode;
mod draft_end_pacing;
pub mod draft_music;
pub mod draft_music_ui;
mod draft_timer_reset;
pub mod intro_film;
pub mod meeting_music;
mod music_options_button;
pub mod music_library;
pub mod music_slot;
mod own_fail_sound;
pub mod preview;
pub mod reactor_track;
mod sound_at_position_fix;
pub mod theme_swap;
pub mod tracks;
pub mod trailer_film;
pub mod trailer_menu;
mod video;
mod vip_death_scream;

use ff_base::prelude::*;

/// A number below `n`. Not the game's own generator: that one belongs to the round.
fn random(n: usize) -> usize { use std::hash::{BuildHasher, Hasher}; (std::hash::RandomState::new().build_hasher().finish() % n as u64) as usize }
/// Mathf.Approximately
fn close(a: f32, b: f32) -> bool { (b - a).abs() < (1e-6 * a.abs().max(b.abs())).max(1e-6) }
/// The source that the game's sound manager plays this clip on.
fn sound_source(clip: AudioClip) -> Option<AudioSource> { SoundManager::instance().live()?.allSources().iter().find(|s| s.0.same(clip))?.1.live() }
/// What the downloads call themselves.
fn agent() -> String { format!("UsefulTORStuff/{}", ff_base::VERSION) }

/// Call it once, where the mod makes its options.
pub fn create_options() { own_fail_sound::create_options() }
provide! { film_playing = || trailer_film::is_playing() || intro_film::is_playing(); }
