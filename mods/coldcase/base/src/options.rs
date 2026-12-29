//! Every option of the mod in the lobby settings, in the order of the C# version. The circle of the winter manor (2220) is made by `summoning()`
//! when the maps register. `options::KRAMPUS.bool()`, `options::KRAMPUS_HUNT.num()`.
//! 2200 to 2219 are the scenes of the costumes: none of them has one yet, so there are no such options, as in C#.
use crate::prelude::*;

macro_rules! opts { ($($(#[$m:meta])* $o:ident),* $(,)?) => { $($(#[$m])* pub static $o: Opt = Opt::new();)* } }
opts! {
    SNOWMEN, SNOWMAN_DELAY, FOOTPRINTS, FOOTPRINT_TIME, LOBBY_SNOWBALLS, SNOWBALL_SOUNDS, TREE, FIREWORKS,
    /// The boots of St. Nicholas in the first round.
    BOOTS,
    KRAMPUS, KRAMPUS_EARLIEST, KRAMPUS_HUNT, MISTLETOE, MISTLETOE_TIME, SNOW_VENTS, SNOW_VENTS_PART, SNOW_VENTS_DIG, BLACK_ICE, BLACK_ICE_COUNT, BLIZZARD, BLIZZARD_TIME, BLIZZARD_VISION,
    /// Summoning circle of the winter manor, only with Unknown's Atlas.
    SUMMONING,
}
pub(crate) fn create() {
    let g = Kind::General;
    let under = |p: &'static Opt| With { parent: Some(p.opt()), ..With::NONE };
    SNOWMEN.on_off(2230, g, "Snowman Bodies", true, With { header: true, heading: "Cold Case: Winter Extras", ..With::NONE });
    SNOWMAN_DELAY.number(2231, g, "Seconds Until A Body Snows Over", 6.0, 2.0, 30.0, 2.0, under(&SNOWMEN));
    FOOTPRINTS.on_off(2232, g, "Footprints In The Snow", false, With::NONE);
    FOOTPRINT_TIME.number(2233, g, "Seconds A Footprint Stays", 5.0, 2.0, 12.0, 1.0, under(&FOOTPRINTS));
    LOBBY_SNOWBALLS.on_off(2234, g, "Lobby Snowball Fight", true, With::NONE);
    SNOWBALL_SOUNDS.on_off(2239, g, "Snowball Sounds", true, With::NONE);
    TREE.on_off(2245, g, "Lobby Christmas Tree", true, With::NONE);
    FIREWORKS.on_off(2246, g, "New Year Fireworks", true, With::NONE);
    BOOTS.on_off(2235, g, "St. Nicholas Boots (First Round)", false, With::NONE);
    KRAMPUS.on_off(2236, g, "Krampus Event", false, With::NONE);
    KRAMPUS_EARLIEST.number(2237, g, "Earliest Seconds Into A Round", 40.0, 20.0, 120.0, 10.0, under(&KRAMPUS));
    KRAMPUS_HUNT.number(2238, g, "Seconds The Krampus Hunts", 40.0, 20.0, 90.0, 5.0, under(&KRAMPUS));
    MISTLETOE.on_off(2240, g, "Mistletoe Truce", false, With::NONE);
    MISTLETOE_TIME.number(2241, g, "Seconds Before The Mistletoe Moves", 45.0, 20.0, 120.0, 5.0, under(&MISTLETOE));
    SNOW_VENTS.on_off(2242, g, "Snowed-In Vents", false, With::NONE);
    SNOW_VENTS_PART.number(2243, g, "Percent Of Vents Snowed In", 50.0, 20.0, 80.0, 10.0, under(&SNOW_VENTS));
    SNOW_VENTS_DIG.number(2244, g, "Seconds To Dig A Vent Free", 3.0, 1.0, 8.0, 1.0, under(&SNOW_VENTS));
    BLACK_ICE.on_off(2253, g, "Black Ice Patches", false, With::NONE);
    BLACK_ICE_COUNT.number(2254, g, "Number Of Ice Patches", 4.0, 2.0, 8.0, 1.0, under(&BLACK_ICE));
    BLIZZARD.on_off(2250, g, "Blizzards", false, With::NONE);
    BLIZZARD_TIME.number(2251, g, "Seconds A Blizzard Lasts", 20.0, 10.0, 40.0, 5.0, under(&BLIZZARD));
    BLIZZARD_VISION.number(2252, g, "Vision In A Blizzard (Percent)", 40.0, 20.0, 80.0, 10.0, under(&BLIZZARD));
}
/// For `cc-maps`, once, before it registers the maps.
pub fn summoning() { SUMMONING.on_off(2220, Kind::General, "Winter Summoning Circle", true, With { header: true, heading: "Cold Case: Hollowmere Winter", ..With::NONE }); }
