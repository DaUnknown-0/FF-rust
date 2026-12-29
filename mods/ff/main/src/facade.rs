//! Hands the functions to `UsefulTORStuff.Native` (loader), behind the classes that other mods look up by name in our assembly.
use ff_base::prelude::*;
use ff_base::{people, ports};
use il2::{net_fn, thunk};
use tor::CustomOption;

macro_rules! give { ($field:literal, $f:expr) => { thunk!(concat!("sset|UsefulTORStuff.Native|", $field) => (), &$f => &Managed) }; }

pub fn install() {
    ff_base::link::slot::ff.set(Some(|| true));
    ff_base::link::slot::ff_has_mod.set(Some(|c| ff_lobby::handshake::known_clients().contains(&c)));
    ff_base::link::slot::ff_mismatch.set(Some(ports::mismatch_message));
    ff_base::link::slot::ff_close_windows.set(Some(ff_shields::window::close));
    ff_base::link::slot::ff_send_paced.set(Some(ff_settings::send_paced));
    ff_base::link::slot::ff_sending.set(Some(ff_settings::sending));
    ff_base::link::slot::ff_queue_full_sync.set(Some(ports::queue_full_sync));
    ff_base::link::slot::ff_bind_title.set(Some(|o, key| loc::bind_title(o, key.to_string().leak())));
    ff_base::link::slot::ff_connections.set(Some(ff_lobby::connection_light::lines));
    ff_base::link::slot::ff_hat_group.set(Some(ff_cosmetics::set_group));
    if il2::own::active() { return; } // no C# mod runs then
    give!("KeyOf", net_fn!("System.Func{PlayerControl,string}", |p: PlayerControl| -> Str { if p.alive() { Str::new(&people::key(p)) } else { Str::NULL } }));
    give!("Mismatch", net_fn!("System.Func{string}", | | -> Str { Str::new(&ports::mismatch_message()) }));
    // the key stays in use for the whole game
    give!("BindTitle", net_fn!("System.Action{TheOtherRoles.CustomOption,string}", |o: Managed, key: Str| { loc::bind_title(&CustomOption(o), key.to_string().leak()) }));
    give!("QueueFullSync", net_fn!("action", | | { ports::queue_full_sync() }));
    give!("CloseNewcomer", net_fn!("action", | | { ff_shields::window::close() }));
    give!("CloseEarlyDeath", net_fn!("action", | | { ff_shields::window::close() }));
    give!("SendPaced", net_fn!("System.Func{string,int}", |ids: Str| -> i32 { ff_settings::send_paced(&ids.to_string().split(',').filter_map(|i| i.parse().ok()).collect::<Vec<_>>()) }));
    give!("Protects", net_fn!("System.Func{int,int,bool}", |shield: i32, id: i32| -> bool { ff_shields::protects(shield, id as u8) }));
    give!("Sending", net_fn!("System.Func{bool}", | | -> bool { ff_settings::sending() }));
    give!("SetGroup", net_fn!("System.Action{string,string,string}", |hat: Str, group: Str, label: Str| { ff_cosmetics::set_group(&hat.to_string(), &group.to_string(), &label.to_string()) }));
    give!("Connections", net_fn!("System.Func{string}", | | -> Str { Str::new(&ff_lobby::connection_light::lines()) }));
}
static SEEN: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
/// The clients that have the mod: a dictionary that others read directly.
pub fn clients() {
    if il2::own::active() { return; }
    let now = ff_lobby::handshake::changes();
    if SEEN.replace(now) == now { return; }
    let ids = ff_lobby::handshake::known_clients().iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    thunk!("call|UsefulTORStuff.Native|Clients" => (), Str::new(&ids) => Str);
}
