//! The host (Host Tools) takes a player who left out of the draft and sends the new pick order. TOR's pick timer keeps running
//! then, so the next player started with the time the other one had used up. This message starts it again on every client.
use ff_base::prelude::*;

on_load! {
    rpc::register(237, |_, sender| {
        if !net::require_host(sender, "draft timer reset") { return; }
        tor::RoleDraft::set_timer(0.0);
        info!("[DraftTimerReset] pick timer restarted (picker left).");
    });
}
