//! The lobby button of the shield for early deaths: the host sees and changes who is protected, guests see the numbers.
use crate::death_time_history::{self as history, AUTO, OFF, ON};
use crate::early_death_shield::{self as shield, Row, Stats};
use crate::{round, window};
use ff_base::prelude::*;

const HOST: &str = "UTSEarlyDeathShieldUI";
const GUEST: &str = "UTSEarlyDeathStatsUI";
/// Which numbers the panel of a guest shows.
static SHOWN: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));

on_load! {
    menu::add("uts.earlydeath", 20, || now::in_lobby_screen() && now::client().is_some() && shield::enabled(),
        || if now::am_host() { trf("uts.earlydeath.lobby_button", &[&shield::count()]) } else { tr("uts.earlydeath.stats_button") }, ui::PINK, click);
    menu::badge("uts.earlydeath", || if now::am_host() { shield::count() } else { 0 });
}
fn click() {
    if window::is_open(HOST) || window::is_open(GUEST) { window::close(); }
    else if now::am_host() { open_host(); }
    else { shield::request_stats(); open_guest(); }
}
pub fn tick() { if window::is_open(GUEST) && shield::stats().1 != SHOWN.get() { open_guest(); } }
pub fn new_lobby() { shield::new_lobby() }

fn percent(x: f32) -> i32 { round(x * 100.0) }
fn average(s: &Stats) -> String {
    match s.average {
        Some(a) => trf("uts.earlydeath.average", &[&percent(a), &s.threshold, &round(a * s.threshold as f32)]),
        None => trf("uts.earlydeath.no_average", &[&3, &s.min_rounds]),
    }
}
/// The average, when a comparison with it makes sense.
fn compare(s: &Stats) -> Option<f32> { s.average.filter(|a| *a > 0.001) }
fn numbers(r: &Row, s: &Stats) -> String {
    if !r.qualified { return trf("uts.earlydeath.stats_few", &[&r.rounds, &s.min_rounds]); }
    match compare(s) {
        Some(a) => trf("uts.earlydeath.stats_ratio", &[&r.rounds, &percent(r.mean), &percent(r.mean / a)]),
        None => trf("uts.earlydeath.stats", &[&r.rounds, &percent(r.mean)]),
    }
}
fn state(r: &Row) -> String { tr(match r.choice { ON => "uts.earlydeath.state_forced", OFF => "uts.earlydeath.state_excluded", _ if r.shield => "uts.earlydeath.state_auto", _ => "uts.earlydeath.state_none" }) }

fn open_host() {
    window::open(HOST, |root| {
        const TOP: f32 = 160.0;
        let s = shield::evaluate();
        let (panel, step) = window::panel(root, 1160.0, TOP, 370.0, s.rows.len(), "uts.earlydeath.title", "uts.earlydeath.subtitle");
        window::sentence(panel, &average(&s), 15.0, Color::WHITE, -TOP + 30.0, 26.0);
        for (i, r) in s.rows.iter().enumerate() {
            let row = ui::row(panel, -TOP - i as f32 * step, step - 6.0, window::INSET, ui::FIELD);
            let (key, name) = now::player(r.id).map(|p| (people::key(p), people::name(p))).unwrap_or_default();
            window::name(row, &name, Color::WHITE, 16.0, 220.0, step - 12.0, 228.0, r.id);
            window::text(row, &numbers(r, &s), 14.0, if r.qualified { Color::WHITE } else { ui::MUTED }, 242.0, 300.0);
            window::text(row, &state(r), 14.0, if r.shield { ui::PINK } else { ui::MUTED }, 548.0, 170.0);
            // Every button writes the choice for this player and shows the panel anew.
            let button = |text: String, x: f32, width: f32, color: Color, choice: i32, meetings: Option<u8>| {
                let (key, name) = (key.clone(), name.clone());
                window::button(row, &text, x, width, step, color, move || {
                    match meetings { Some(m) => history::set_meetings(&key, &name, m), None => history::set_choice(&key, &name, choice) }
                    shield::refresh();
                    open_host();
                });
            };
            if r.shield { button(tr("uts.earlydeath.btn_unprotect"), -10.0, 136.0, ui::RED, OFF, None); } else { button(tr("uts.earlydeath.btn_protect"), -10.0, 136.0, ui::PINK, ON, None); }
            if r.choice != AUTO { button(tr("uts.earlydeath.btn_auto"), -154.0, 84.0, ui::GREY, AUTO, None); }
            if r.choice == ON { button(trf("uts.earlydeath.btn_meetings", &[&r.meetings]), -246.0, 130.0, ui::TEAL, ON, Some(r.meetings % history::MAX_MEETINGS + 1)); }
        }
    });
}

fn open_guest() {
    window::open(GUEST, |root| {
        const TOP: f32 = 190.0;
        let (stats, serial) = shield::stats();
        SHOWN.set(serial);
        let here = |id: u8| now::player(id).filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected()));
        let rows: Vec<(&Row, PlayerControl)> = stats.iter().flat_map(|s| &s.rows).filter_map(|r| Some((r, here(r.id)?))).collect();
        let (panel, step) = window::panel(root, 1000.0, TOP, 400.0, rows.len(), "uts.earlydeath.viewer_title", "uts.earlydeath.viewer_subtitle");
        let Some(s) = &stats else { return window::sentence(panel, &tr("uts.earlydeath.waiting"), 16.0, Color::WHITE, -TOP + 50.0, 30.0) };
        window::sentence(panel, &average(s), 15.0, Color::WHITE, -TOP + 60.0, 26.0);
        let me = now::me();
        if let Some((r, _)) = rows.iter().find(|r| Some(r.1) == me) {
            let you = match compare(s) {
                _ if !r.qualified => trf("uts.earlydeath.you_few", &[&r.rounds, &s.min_rounds]),
                Some(a) => trf("uts.earlydeath.you", &[&percent(r.mean), &percent(r.mean / a)]),
                None => trf("uts.earlydeath.you_noavg", &[&percent(r.mean)]),
            };
            window::sentence(panel, &you, 15.0, ui::PINK, -TOP + 32.0, 26.0);
        }
        for (i, (r, p)) in rows.iter().enumerate() {
            let mine = Some(*p) == me;
            let row = ui::row(panel, -TOP - i as f32 * step, step - 6.0, window::INSET, if mine { ui::FIELD_LIGHT } else { ui::FIELD });
            let mut name = people::name(*p);
            if mine { name = format!("{name} {}", tr("uts.earlydeath.you_tag")); }
            window::name(row, &name, if mine { ui::PINK } else { Color::WHITE }, 16.0, 240.0, step - 12.0, 248.0, r.id);
            window::text(row, &numbers(r, s), 14.0, if r.qualified { Color::WHITE } else { ui::MUTED }, 264.0, 380.0);
            let mut text = state(r);
            if r.choice == ON && r.meetings > 1 { text = trf("uts.earlydeath.until_meeting", &[&text, &r.meetings]); }
            ui::label(row, &text, 14.0, if r.shield { ui::PINK } else { ui::MUTED }, window::RIGHT, v2(-16.0, 0.0), v2(250.0, 0.0), TextAlignmentOptions::Right);
        }
    });
}
