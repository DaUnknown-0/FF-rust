//! Package replay of TOR - Forgotten Fixes: the last round again on the minimap, in the lobby. And who has not come back to it yet.
#![allow(non_upper_case_globals)]
mod host;
mod lobby_return_watch;
mod map_image;
mod markers;
mod pack;
mod record;
mod reports;
mod timeline;
mod view;
mod votes;
mod world;

use ff_base::prelude::*;

/// Call it where the C# mod creates the option of the replay.
pub fn create_options() {
    record::ON.on_off(1397, Kind::General, "Round Replay In The Lobby", true, With::HEADER);
    record::ON.title("uts.replay.option_name");
}
every_frame! { REPLAY @2; { record::tick(); view::tick(); lobby_return_watch::tick(); } }
provide! {
    replay_button = record::button;
    open_replay = view::open;
    close_replay = view::close;
    return_card_height = lobby_return_watch::height;
}

/// RRGGBB
fn hex(c: Color) -> String { let c = Color32::from(c); format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b) }
/// A plain box, its place measured from the upper left corner of the parent.
fn boxed(parent: GameObject, at: Vector2, size: Vector2, color: Color) -> Image { let i = ui::image(parent, "B", ui::solid(), color); ui::place(i.gameObject(), ui::TOP_LEFT, at, size); i }
fn show(o: GameObject, on: bool) { if o.alive() && engine::active_self(o) != on { o.SetActive(on); } }
fn styled(t: TextMeshProUGUI, style: FontStyles) -> TextMeshProUGUI { t.set_fontStyle(style); t }
fn one_line(t: TextMeshProUGUI) -> TextMeshProUGUI { t.set_enableWordWrapping(false); t }
/// Bold on one line with a black edge: readable on light and on dark ground.
fn edged(t: TextMeshProUGUI, width: f32) -> TextMeshProUGUI {
    one_line(styled(t, FontStyles::Bold)).set_outlineWidth(width);
    t.set_outlineColor(Color32 { r: 0, g: 0, b: 0, a: 255 });
    t
}
/// Remembers what was drawn last: texts and marks are only made again when `changed` says so.
struct Last<T>(Cell<Option<T>>);
impl<T: Copy + PartialEq> Last<T> {
    const fn new() -> Self { Last(Cell::new(None)) }
    fn changed(&self, v: T) -> bool { self.0.replace(Some(v)) != Some(v) }
    fn forget(&self) { self.0.set(None) }
}
