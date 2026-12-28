//! One log line for everybody who leaves: why, and in which part of the game. That is how lost connections are looked into later.
use ff_base::prelude::*;

static ROUND: MainCell<Cell<Option<f32>>> = MainCell::new(Cell::new(None));
fn phase() -> String {
    let Some(c) = now::client() else { return "menu".into() };
    if !now::started() { return c.GameState().name().map_or("?".into(), str::to_lowercase); }
    if ports::draft_running() { "role draft" } else if now::intro() { "intro" } else if now::meeting() { "meeting" } else if now::exile() { "exile" } else { "round" }.into()
}
fn clock() -> String { ROUND.get().map(|t| format!(", {:.0} s after round start", engine::real_time() - t)).unwrap_or_default() }
pub(crate) fn why(r: DisconnectReasons) -> String { r.name().map_or(r.0.to_string(), String::from) }
patch! { ROUND_STARTS = ShipStatus::M_Start, (this: ShipStatus); postfix { ROUND.set(Some(engine::real_time())); } }
patch! { LEFT = GameData::M_HandleDisconnect_PlayerControl_DisconnectReasons, (this: GameData, player: PlayerControl, reason: DisconnectReasons); postfix {
    let name = now::data(player).map_or("?".into(), |d| d.PlayerName().to_string());
    let left = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).count();
    info!("[LeaveDiag] {name} left: reason {}, phase {}{}, {left} still connected.", why(reason), phase(), clock());
} }
patch! { I_LEAVE = AmongUsClient::M_ExitGame, (this: AmongUsClient, reason: DisconnectReasons); prefix { info!("[LeaveDiag] this client leaves: reason {}, phase {}{}.", why(reason), phase(), clock()); Run } }
patch! { CONNECTION_ENDS = InnerNetClient::M_HandleDisconnect, (this: InnerNetClient, reason: DisconnectReasons, text: Str); prefix {
    info!("[LeaveDiag] the connection ended: reason {}, '{}', phase {}{}.", why(reason), if text.is_null() { String::new() } else { text.to_string() }, phase(), clock());
    Run
} }
