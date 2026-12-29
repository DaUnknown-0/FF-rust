//! Unknown's Cold Case, the costumes (`season::wear`), the boots of St. Nicholas and the pets for the wardrobe of Forgotten Fixes.
mod boots;
mod pets;
use cc_base::prelude::*;
use season::wear::{self, Def, Look, Wardrobe};

const fn figure(key: &'static str, name: &'static str) -> Def { Def::new(key, name).look(Look { accent: true, bodyless: true, ..Look::PLAIN }) }
/// In the order of the shop. New ones go to the end.
static COSTUMES: [Def; 21] = [
    figure("krampus", "Winter Krampus"), figure("snowman", "Winter Snowman"), figure("gingerbread", "Winter Gingerbread"), figure("yeti", "Winter Yeti"), figure("xmassweater", "Winter Christmas Sweater"),
    figure("santa", "Winter Santa Claus"), figure("elf", "Winter Elf"), figure("nutcracker", "Winter Nutcracker"), figure("snowqueen", "Winter Snow Queen"), figure("snowglobe", "Winter Snow Globe"),
    figure("skipatrol", "Winter Ski Patrol"), figure("gondola", "Winter Gondola"), figure("marketstall", "Winter Market Stall"), figure("lucia", "Winter Saint Lucia"), figure("conductor", "Winter Night Conductor"),
    figure("jackfrost", "Winter Jack Frost"), figure("xmastree", "Winter Christmas Tree"), figure("giftbox", "Winter Gift Box"), figure("tomte", "Winter Tomte"), figure("lumberjack", "Winter Lumberjack"),
    figure("sweep", "Winter Chimney Sweep"),
];
static WARDROBE: Wardrobe = Wardrobe::new(wear::Setup {
    of: &SEASON, own: &COSTUMES, extra: None, file: "UC_CC_", tag: "[ColdCase]", word: "Winter", root: "ColdCaseKill", command: "/loadwinter", repo: "UnknownsColdCase-Assets", hat_scenes: false, alone: &[],
    // none of them has a scene yet, one from the net may
    allowed: |_| now::free_play() || SEASON.host_has(), form: |_| None,
});

pub fn start() {
    WARDROBE.open();
    SEASON.on_reload(|who| wear::online::refresh(&WARDROBE, true, who));
    pets::start();
    boots::start();
}
cc_base::provide! {
    costume_hats = || WARDROBE.hat_ids();
    bodyless = |hat| WARDROBE.by_id(hat).is_some_and(|c| c.look.get().bodyless);
    boots_wanted = boots::wanted;
    boot_opened = boots::opened;
    boot_picture = boots::card;
}
