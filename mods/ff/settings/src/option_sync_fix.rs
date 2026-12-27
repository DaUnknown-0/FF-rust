//! Receiving and sending the options of a lobby. The Other Roles takes the settings of anybody, stops at an option it does not know
//! and sends everything in one burst.
use crate::{options, paced_option_sync, settings_change_marks as marks};
use ff_base::prelude::*;
use tor::{CustomOption, RPCProcedure};

const SHARE: u8 = tor::CustomRPC::ShareOptions.0 as u8;
/// The sender of the message that is being read, when he may not set options.
static REFUSED: MainCell<Cell<Option<u8>>> = MainCell::new(Cell::new(None));

patch! { SENDER = PlayerControl::M_HandleRpc, (this: PlayerControl, call_id: u8, reader: MessageReader); prefix @FIRST {
    if call_id == SHARE {
        let stranger = this.alive() && !now::mine(this) && now::client().is_some_and(|c| c.HostId() != this.OwnerId());
        REFUSED.set(stranger.then(|| this.PlayerId()));
    }
    Run
} }
patch_tor! { pub RECEIVE = RPCProcedure::M_HandleShareOptions, (count: u8, reader: MessageReader); when { crate::ready() } prefix {
    if let Some(who) = REFUSED.take() {
        warning!("[OptionSync] refused a settings block from player {who}, who is not the host - TOR itself applies these unconditionally (AUDIT TOR-H3).");
        return Skip;
    }
    if let Err(e) = guard(|| receive(count, reader)) { error!("[OptionSync] receive failed: {e}"); }
    Skip
} }
fn receive(count: u8, reader: MessageReader) {
    let all = options::all();
    // First read to the end, then change: a change can lead to other messages.
    let mut rows = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (id, value) = (reader.ReadPackedUInt32(), reader.ReadPackedUInt32());
        let Some(o) = all.get(id as i32) else { continue };
        if value as usize >= o.size() { warning!("[OptionSync] option {id}: value {value} is outside the local list of {} entries (different mod version?), skipped.", o.size()); continue; }
        rows.push((o, value as i32));
    }
    let last = rows.len().wrapping_sub(1);
    for (n, (o, value)) in rows.into_iter().enumerate() {
        let done = guard(|| {
            // Most of a full sync is known already. The last one tells the player that something came.
            if n == last || o.reacts() || o.opt.selection() != value {
                o.opt.updateSelection(value, n == last);
                if o.opt.selection() != value { o.opt.updateSelection(value, false); }
            }
            gate::record(o.id);
        });
        if let Err(e) = done { warning!("[OptionSync] Option {}: {e}", o.id); }
    }
    marks::touch();
}
// All options at once: they wait in the queue instead.
patch_tor! { pub SEND = CustomOption::M_ShareOptionSelections, (); when { crate::ready() } prefix { paced_option_sync::queue_full_sync(); Skip } }
