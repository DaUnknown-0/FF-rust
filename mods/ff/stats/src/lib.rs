//! Package stats of TOR - Forgotten Fixes: the statistics of the evening, and what a player gets told about deaths and votes.
#![allow(non_upper_case_globals)]
mod card;
mod chat_mention;
mod colorblind_labels;
mod end_screen;
mod ghost_kill_feed;
mod meeting_grid_fit;
mod meeting_plates;
mod session_book;
mod session_stats;
mod session_stats_ui;
mod session_wire;
mod task_compass;
mod vote_history;

use ff_base::prelude::*;

/// Call it where the C# mod creates the vote history: after the map ping, before the number of impostors.
pub fn create_vote_option() { vote_history::create_options() }
/// Call it after the options of the shields.
pub fn create_options() {
    session_stats::create_options();
    ghost_kill_feed::create_options();
    task_compass::create_options();
}

il2::fields! { struct Tasks of "System.Tuple{int,int}" { done: i32 = "m_Item1", all: i32 = "m_Item2" } }
/// Finished tasks and all tasks, as The Other Roles counts them.
fn tasks(d: NetworkedPlayerInfo) -> Tasks { Tasks::of(&tor::TasksHandler::taskInfo(d)) }
/// RRGGBB
fn hex(c: Color) -> String { let c = Color32::from(c); format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b) }
/// A name must not bring tags into a text.
fn plain(name: &str) -> String { name.replace(['<', '>'], "") }
/// Tags (`<...>`, true) and the text between them.
fn parts(mut s: &str) -> Vec<(bool, &str)> {
    let mut l = Vec::new();
    while let Some((from, to)) = s.find('<').and_then(|i| Some((i, i + s[i..].find('>')? + 1))) {
        l.push((false, &s[..from]));
        l.push((true, &s[from..to]));
        s = &s[to..];
    }
    l.push((false, s));
    l
}
/// The text with `instead` for every tag.
fn without_tags(s: &str, instead: &str) -> String { parts(s).into_iter().map(|(tag, s)| if tag { instead } else { s }).collect() }

/// One part failing must not keep the others from running.
fn each(parts: &[fn()]) { for f in parts { if let Err(e) = guard(f) { error!("[Stats] {e}"); } } }

static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
/// Something is wanted at once: do not wait for the next quarter of a second.
fn tick_now() { NEXT.set(0.0) }
every_frame! { QUARTER_SECOND @4; {
    let t = engine::real_time();
    if t < NEXT.get() { return; }
    NEXT.set(t + 0.25);
    each(&[session_stats::tick, session_stats_ui::tick, ghost_kill_feed::tick, end_screen::tick]);
} }
patch! { INTRO_OVER = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { each(&[vote_history::clear, end_screen::clear, meeting_plates::round_starts]); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    each(&[session_stats_ui::close, session_stats::new_lobby, vote_history::clear, end_screen::clear, meeting_plates::clear]);
} }
patch_tor! { SHOT = tor::RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, role: u8);
    prefix { session_stats::guess(killer, dying, guessed); Run }
    postfix { if killer == dying { end_screen::wrong_guess(killer, guessed, role); } }
}

provide! {
    round_captured = session_stats::round_captured;
    count_shield = session_stats::count_shield;
    rename_stats_key = session_stats::rename_key;
    clear_round_counts = session_stats::clear_round_counts;
    link_name = session_stats_ui::link_name;
    cause_of = ghost_kill_feed::cause_of;
    describe_death = ghost_kill_feed::describe;
    who = ghost_kill_feed::who;
    colorblind_on = colorblind_labels::on;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tags() {
        assert_eq!(parts("a<b>c<i>"), [(false, "a"), (true, "<b>"), (false, "c"), (true, "<i>"), (false, "")]);
        assert_eq!(without_tags("<color=#f00>Al</color>\nx < y", ""), "Al\nx < y");
        assert_eq!((hex(Color::rgb(1.0, 0.5, 0.0)), plain("<b>Al")), ("FF8000".into(), "bAl".into()));
    }
}
