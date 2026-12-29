//! The minigames of the winter maps in their costumes (C# GlacierTasksA to C, WinterManorTasksA to D, WinterTasksChute, WinterTaskKit).
//! Data only: `season::dress` puts it on. The Glacier Lodge's pictures are `task_glacier_<kind>_<part>.png`, the manor's `task_wm_..`.
use atlas_base::games;
use atlas_base::map::Def;
use game::TaskTypes as T;
use season::dress::{art, dress, skin, Skin};

/// A game that shows another game's set of pictures: `task_<src>_<part>.png` of `kind` becomes `task_<prefix>_<src>_<part>.png`.
fn lend(d: &mut Def, prefix: &str, kind: &str, src: &str, parts: &[&str]) {
    if !games::knows(kind) { return; }
    for p in parts { art(d, kind, &format!("task_{src}_{p}.png"), format!("task_{prefix}_{src}_{p}.png")); }
}

const TAPROOM: &[&str] = &["tower", "handle", "mug", "counter", "fill", "back"];
const STOKE: &[&str] = &["stove", "door", "log", "basket", "fire", "embers", "scene"];
const BOARD: &[&str] = &["board", "pointer", "bolt"];
const CHUTE: &[&str] = &["piece0", "piece1", "piece2", "hatch", "item0", "item1", "bin0", "bin1"];

static GLACIER: &[Skin] = &[
    // GlacierTasksA
    skin(&[T::SwipeCard], "skipass", Some("Validate the Ski Pass"), &["reader", "card", "post", "arm", "scene"]),
    skin(&[T::UnlockManifolds], "cablebrake", Some("Release the Cable Brakes"), &["caliper", "open", "lever", "base", "scene"]),
    // small gondolas on the rope: the picture of the gondola of "swing"
    Skin { art: &[("task_geartrain_cabin.png", "task_glacier_swing_cabin.png")], ..skin(&[T::StartReactor], "geartrain", Some("Restart the Lift"), &["plate", "gear0", "gear1", "gear2", "button", "pulley"]) },
    skin(&[T::StabilizeSteering], "swing", Some("Steady the Gondola"), &["sky", "cabin"]),
    skin(&[T::ClearAsteroids], "snowcannon", Some("Fire the Snow Cannons"), &["slope", "base", "barrel", "patch", "snow"]),
    skin(&[T::CleanO2Filter], "shovel", Some("Clear the Snow Grates"), &["grate", "pile", "shovel", "steam"]),
    skin(&[T::ResetReactor], "brakewheel", Some("Runaway Gondola"), &["wheel", "gauge", "scene"]),
    skin(&[T::RestoreOxy], "siren", Some("Avalanche Warning"), &["body", "crank", "lever", "scene"]),
    skin(&[T::FixWiring], "thaw", Some("Thaw the Junction Boxes"), &["box", "switch", "gun", "ice"]),
    skin(&[T::PolishRuby], "windgauge", Some("Free the Wind Gauge"), &["cup", "hub", "ice", "crack", "vane", "mast", "scene"]),
    // GlacierTasksB: look after the guests (sauna and bar), stoke the stoves (wood, then stoves), the snow report (probe, then board)
    skin(&[T::AlignEngineOutput], "infusion", Some("Look After the Guests"), &["bucket", "ladle", "stove", "bench", "towel", "cloud", "scene"]),
    skin(&[T::FuelEngines], "chop", Some("Stoke the Stoves"), &["stump", "log", "half", "axe", "pile", "scene"]),
    Skin { art: &[("task_riskboard_card.png", "task_glacier_snowprobe_card.png")], ..skin(&[T::UploadData], "snowprobe", Some("Log the Snow Report"), &["grip", "rock", "flag", "card", "snow", "ground", "scene"]) },
    skin(&[T::FixShower], "skiwax", Some("Wax the Skis"), &["ski", "wax", "scraper", "bench", "gloss", "scene"]),
    skin(&[T::PickUpTowels], "resurface", Some("Resurface the Ice"), &["rink", "machine"]),
    skin(&[T::CleanToilet], "stickroast", Some("Roast Marshmallows"), &["fire", "stick", "top", "bottom", "flame", "scene"]),
    // GlacierTasksC
    Skin { art: &[("task_pullstart_scene.png", "task_glacier_chop_scene.png")], ..skin(&[T::CalibrateDistributor], "pullstart", Some("Tune the Generator"), &["engine", "grip", "choke", "gauge", "lever", "dial", "needle"]) },
    skin(&[T::DivertPower], "patchboard", Some("Route the Power"), &["board", "jack", "plug", "card", "lever", "plate"]),
    Skin { text: &[("ALL FOUR ARE BURNING", "ALL FOUR TORCHES BURN")], ..skin(&[T::PrimeShields], "matchlight", Some("Light the Slope Torches"), &["wreath", "candle", "box", "match", "flame", "scene"]) },
    Skin {
        art: &[("task_sack_scene.png", "task_glacier_siren_scene.png")],
        text: &[("PUT THE PAPER IN THE SACK", "PUT THE TRASH IN THE BAG"), ("SACK TIED", "BAG TIED"), ("HEAVE!", "INTO THE BIN!")],
        ..skin(&[T::EmptyGarbage], "sack", Some("Take Out the Trash"), &["open", "closed", "item0", "item1", "item2", "item3", "item4", "chute"])
    },
    Skin { text: &[("PERFECT BATCH", "PERFECT BREW"), ("MATCH THE SAMPLE", "MATCH THE TEA COLOUR")], ..skin(&[T::InspectSample], "recipe", Some("Brew the Rescue Tea"), &["pot", "card", "ing0", "ing1", "ing2", "ladle", "spoon", "scene", "fill", "gloss", "trivet"]) },
    Skin { art: &[("task_darksearch_flame.png", "task_glacier_stickroast_flame.png")], ..skin(&[T::FixLights], "darksearch", None, &["box", "fuse", "fuse_sooty", "spare_tray", "plate", "lever", "candle"]) },
    skin(&[T::FixComms], "tuner", None, &["antenna", "ice", "radio", "knob"]),
    skin(&[T::ChartCourse], "scope", Some("Aim the Telescope"), &["ring", "comet", "sleigh", "knob"]),
    // WinterTasksChute
    Skin {
        art: &[("task_chute_scene0.png", "task_glacier_siren_scene.png"), ("task_chute_scene1.png", "task_glacier_skiwax_scene.png")],
        text: &[("THE CHUTE IS CLEAR", "THE SKI CHUTE IS CLEAR"), ("ALL SORTED", "SKIS AND POLES PUT AWAY")],
        ..skin(&[T::EmptyChute], "chute", Some("Clear the Ski Chute"), CHUTE)
    },
];

pub fn glacier(d: &mut Def) {
    dress(d, GLACIER, "glacier", &[]);
    lend(d, "glacier", "infusion", "taproom", TAPROOM);
    lend(d, "glacier", "taproom", "taproom", TAPROOM);
    lend(d, "glacier", "chop", "stoke", STOKE);
    lend(d, "glacier", "stoke", "stoke", STOKE);
    lend(d, "glacier", "snowprobe", "riskboard", BOARD);
    lend(d, "glacier", "riskboard", "riskboard", BOARD);
    if games::knows("riskboard") { art(d, "riskboard", "task_riskboard_card.png", "task_glacier_snowprobe_card.png".into()); }
    // the rescue team: a costume over the scan of the game
    for p in ["scene", "frost"] { art(d, "warmup", &format!("task_warmup_{p}.png"), format!("task_glacier_warmup_{p}.png")); }
}

static MANOR: &[Skin] = &[
    // WinterManorTasksA
    skin(&[T::UploadData], "tapedeck", Some("Record the Carols"), &["mic", "reel", "knob", "player", "roller", "lever", "note", "meter"]),
    skin(&[T::EmptyGarbage], "sack", Some("Take Out the Wrapping Paper"), &["open", "closed", "item0", "item1", "item2", "item3", "item4", "chute", "scene"]),
    skin(&[T::FixWiring], "bulbs", Some("Hang the Fairy Lights"), &["rail", "bulb", "dead", "cap", "box", "plug"]),
    skin(&[T::SwipeCard], "signature", Some("Sign the Guest Book"), &["book", "ink", "quill", "blotter"]),
    skin(&[T::UnlockSafe], "wallsafe", Some("Unlock the Safe"), &["safe", "open", "painting", "lamp", "book", "bookopen", "note", "dial", "sym0", "sym1", "sym2", "sym3", "sym4", "sym5"]),
    Skin { art: &[("task_moodlight_knob.png", "task_wm_tapedeck_knob.png")], ..skin(&[T::CalibrateDistributor], "moodlight", Some("Balance the Dimmer Board"), &["base", "key", "fill", "back"]) },
    skin(&[T::ResetBreakers], "boilers", Some("Release the Boiler Pressure"), &["pipes", "gauge", "wheel", "steam"]),
    skin(&[T::DivertPower], "patchboard", Some("Route Generator Power"), &["board", "jack", "plug", "card", "lever", "plate"]),
    // WinterManorTasksB (the names are those of the map file)
    skin(&[T::RestoreOxy], "hearth", None, &["fireplace", "grate", "log", "basket", "matchbox", "strip", "match", "bellows", "flame"]),
    Skin { art: &[("task_darksearch_flame.png", "task_wm_hearth_flame.png")], ..skin(&[T::FixLights], "darksearch", None, &["box", "fuse", "fuse_sooty", "spare_tray", "plate", "lever", "candle"]) },
    Skin {
        art: &[("task_seals_rune0.png", "task_villa_rune1.png"), ("task_seals_rune1.png", "task_villa_rune3.png"), ("task_seals_rune2.png", "task_villa_rune5.png"), ("task_seals_rune3.png", "task_villa_rune7.png"), ("task_seals_rune4.png", "task_villa_rune9.png")],
        ..skin(&[T::ResetReactor], "seals", None, &["circle", "seal", "ice"])
    },
    skin(&[T::FixComms], "tuner", None, &["antenna", "ice", "radio", "knob"]),
    skin(&[T::ChartCourse], "dome", None, &["dome", "card"]),
    skin(&[T::StabilizeSteering], "scope", None, &["ring", "comet", "sleigh", "knob"]),
    skin(&[T::CleanO2Filter], "sweep", None, &["shaft", "soot", "brush", "ash", "boot", "wishlist"]),
    Skin {
        art: &[("task_slidebox_rune0.png", "task_villa_rune0.png"), ("task_slidebox_rune1.png", "task_villa_rune2.png"), ("task_slidebox_rune2.png", "task_villa_rune4.png"), ("task_slidebox_rune3.png", "task_villa_rune6.png")],
        ..skin(&[T::UnlockManifolds], "slidebox", None, &["box", "lid", "bolt", "figure"])
    },
    // WinterManorTasksC
    skin(&[T::InspectSample], "recipe", Some("Mix the Mulled Wine"), &["pot", "card", "ing0", "ing1", "ing2", "ladle", "spoon", "scene", "fill", "gloss", "trivet"]),
    Skin {
        // the generator step runs under the kind "handpump" (the factory takes odd steps), so both sets of pictures are here
        art: &[("task_funnel_can.png", "task_wm_funnel_can.png"), ("task_funnel_generator.png", "task_wm_funnel_generator.png"), ("task_funnel_funnel.png", "task_wm_funnel_funnel.png"), ("task_funnel_scene.png", "task_wm_handpump_scene.png")],
        ..skin(&[T::FuelEngines], "handpump", Some("Refuel the Generators"), &["pump", "handle", "can", "ice", "scene"])
    },
    Skin { art: &[("task_funnel_scene.png", "task_wm_handpump_scene.png")], ..skin(&[], "funnel", None, &["can", "generator", "funnel"]) },
    skin(&[T::FixShower], "measure", Some("Water the Winter Plants"), &["tap", "can", "pot", "plant0", "plant1", "plant2", "scene", "window", "wet"]),
    Skin { art: &[("task_snap_scene.png", "task_wm_measure_scene.png")], ..skin(&[T::PickUpTowels], "snap", Some("Feed the Plant"), &["stem", "head_open", "head_shut", "tongs", "meat", "plate"]) },
    skin(&[T::CleanToilet], "chestnuts", Some("Roast Chestnuts"), &["fire", "pan", "raw", "open", "burnt", "bowl", "scene"]),
    // "Tune the Generator" has two tasks on this map (the borrowed PutAwayPistols and AlignEngineOutput)
    Skin { art: &[("task_pullstart_scene.png", "task_wm_handpump_scene.png")], ..skin(&[T::PutAwayPistols, T::AlignEngineOutput], "pullstart", Some("Tune the Generator"), &["engine", "grip", "choke", "gauge", "lever", "dial", "needle"]) },
    skin(&[T::PolishRuby], "orders", Some("Grab Hot Cocoa"), &["dispenser", "lever", "cup", "top0", "top1", "top2", "slip", "tray", "scene", "fill"]),
    skin(&[T::PrimeShields], "matchlight", Some("Light the Advent Candles"), &["wreath", "candle", "box", "match", "flame", "scene"]),
    // WinterManorTasksD
    skin(&[T::ClearAsteroids], "crows", Some("Shoo the Crows"), &["scene", "glide", "flare", "sit", "flap", "scarecrow", "feeder", "post", "bell"]),
    // WinterTasksChute
    Skin {
        art: &[("task_chute_scene0.png", "task_wm_matchlight_scene.png"), ("task_chute_scene1.png", "task_wm_measure_scene.png")],
        text: &[("PULL OUT THE TOP ONE FIRST", "PULL OUT THE TOP LOG FIRST"), ("THE CHUTE IS CLEAR", "THE COAL CAN RUN AGAIN"), ("ALL SORTED", "COAL AND LOGS SORTED")],
        ..skin(&[T::EmptyChute], "chute", Some("Clear the Coal Chute"), CHUTE)
    },
];

pub fn manor(d: &mut Def) {
    dress(d, MANOR, "wm", &[]);
    for p in ["scene", "frost"] { art(d, "warmup", &format!("task_warmup_{p}.png"), format!("task_wm_warmup_{p}.png")); }
}
