//! TOR's chat commands, without its two mistakes: `/gm` alone changed the mode, and `/ban` and `/kick` threw on unknown names.
use ff_base::prelude::*;
use tor::{CustomGamemodes, RPCProcedure, RoleInfo};

/// The player with exactly this name. A player without data ends the command like in TOR: with an exception, and TOR's own code runs.
fn named(is_it: impl Fn(&str) -> bool) -> Option<PlayerControl> { now::players().into_iter().find(|p| is_it(&now::data(*p).expect("player without data").PlayerName().to_string())) }
fn after(text: &str, n: usize) -> String { text.chars().skip(n).collect() }
fn mode_of(name: &str) -> Option<CustomGamemodes> {
    [("prop", CustomGamemodes::PropHunt), ("ph", CustomGamemodes::PropHunt), ("guess", CustomGamemodes::Guesser), ("gm", CustomGamemodes::Guesser),
        ("hide", CustomGamemodes::HideNSeek), ("hn", CustomGamemodes::HideNSeek), ("classic", CustomGamemodes::Classic), ("cl", CustomGamemodes::Classic)]
        .into_iter().find(|(start, _)| name.starts_with(start)).map(|(_, m)| m)
}
/// true: it was a command, the text must not be sent.
fn run(client: AmongUsClient, me: PlayerControl, chat: ChatController, text: &str) -> bool {
    let say = |line: &str| chat.AddChat(me, line, true);
    let lower = text.to_lowercase();
    let mut handled = false;
    if !now::started() {
        let ban = lower.starts_with("/ban ");
        if ban || lower.starts_with("/kick ") {
            let name = after(text, if ban { 5 } else { 6 });
            if let Some(p) = named(|n| n == name).filter(|_| client.CanBan()) {
                let c = client.GetClient(p.OwnerId());
                if !c.is_null() { client.KickPlayer(c.Id(), ban); handled = true; }
            }
        } else if lower == "/gm" || lower.starts_with("/gm ") {
            handled = true;
            match mode_of(after(&lower, 4).trim()) {
                None => say("Usage: /gm classic | guesser | hidenseek | prophunt"),
                Some(mode) if now::am_host() => {
                    RPCProcedure::shareGamemode(mode.0 as u8);
                    rpc::send_raw(tor::CustomRPC::ShareGamemode.0 as u8, -1, |w| w.Write_Byte(mode.0 as u8));
                    say(&format!("Gamemode set to {}.", mode.name().unwrap_or_default()));
                }
                Some(_) => say("Nice try, but you have to be the host to use this feature"),
            }
        }
    }
    if now::free_play() {
        if lower == "/murder" {
            me.Exiled();
            now::hud().expect("no HUD").KillOverlay().ShowKillAnimation(me.Data(), me.Data());
            handled = true;
        } else if lower.starts_with("/color ") {
            handled = true;
            match after(text, 7).trim().parse::<i32>() {
                Err(_) => say("Unable to parse color id\nUsage: /color {id}"),
                Ok(n) => { me.SetColor(n.clamp(0, Palette::PlayerColors().len() as i32 - 1)); say("Changed color succesfully"); }
            }
        }
    }
    if lower.starts_with("/tp ") && now::i_am_dead() {
        let name = after(text, 4).to_lowercase();
        if let Some(p) = named(|n| n.to_lowercase() == name) { me.transform().set_position(p.transform().position()); handled = true; }
    }
    if lower.starts_with("/role") {
        let role = RoleInfo::getRoleInfoForPlayer(me, false).to_vec().into_iter().next().expect("no role");
        if !role.same(&RoleInfo::impostor()) && !role.same(&RoleInfo::crewmate()) { say(&RoleInfo::GetRoleDescription(&role).to_string()); handled = true; }
    }
    handled
}
patch_tor! { SEND = "TheOtherRoles.Modules.ChatCommands+SendChatPatch|Prefix", (chat: ChatController) -> (goes_on: bool); prefix {
    let (Some(chat), Some(client), Some(me)) = (chat.live(), now::client(), now::me()) else { return Run };
    let Some(field) = chat.freeChatField().live() else { return Run };
    let handled = run(client, me, chat, &field.Text().to_string());
    if handled { field.Clear(); chat.quickChatMenu().Clear(); }
    goes_on = !handled;
    Skip
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes() {
        let of = |s: &str| mode_of(after(s, 4).trim()).map(|m| m.0);
        assert_eq!([of("/gm"), of("/gm x"), of("/gm classic"), of("/gm  hn"), of("/gm ph"), of("/gm gm"), of("/gm guesser")], [None, None, Some(0), Some(2), Some(3), Some(1), Some(1)]);
    }
}
