//! Unknown's Cold Case: the winter maps (C# WinterMaps, WinterManor/*, Glacier*, *WinterWorld, WinterTaskKit). Notes: `NOTES.md`.
mod express;
mod gondola;
mod ice;
mod intro;
mod manor_world;
mod maps;
mod market;
mod outdoor;
mod summon;
mod tables;
mod tasks;

// what the winter extras ask about the maps
cc_base::provide! { on_rink = ice::on_ice; manor_indoor = manor_world::indoor; train_indoor = express::indoor; }

pub fn start() {
    cc_base::options::summoning();
    maps::start();
    manor_world::start();
    market::start();
    ice::start();
    express::start();
    gondola::start();
    summon::start();
}

il2::on_test! {
    // `do tormods ccsab reactor|lights|o2|comms|fix`: the sabotages of the game, as the impostor would start them
    "ccsab" => |a| {
        use atlas_base::prelude::*;
        let Some(ship) = ShipStatus::Instance().live() else { return "no ship".into() };
        let system = |s: SystemTypes| ship.RpcUpdateSystem(SystemTypes::Sabotage, s.0 as u8);
        match a.first().copied() {
            Some("reactor") => system(SystemTypes::Reactor),
            Some("lights") => system(SystemTypes::Electrical),
            Some("o2") => system(SystemTypes::LifeSupp),
            Some("comms") => system(SystemTypes::Comms),
            Some("fix") => {
                ship.RpcUpdateSystem(SystemTypes::Reactor, 16);
                ship.RpcUpdateSystem(SystemTypes::LifeSupp, 16);
                ship.RpcUpdateSystem(SystemTypes::Comms, 0);
                if let Some(e) = atlas_base::sabotage::system::<SwitchSystem>(SystemTypes::Electrical) { e.set_ActualSwitches(e.ExpectedSwitches()); e.set_IsDirty(true); }
            }
            _ => (),
        }
        "ok".into()
    };
}
