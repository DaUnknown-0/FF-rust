//! Pets for the wardrobe of Forgotten Fixes. Without it nobody asks for them.
use cc_base::prelude::*;
use season::ff;

const PETS: [(&str, &str); 5] = [("reindeer", "Mini Reindeer"), ("penguin", "Scarf Penguin"), ("gingerbread", "Gingerbread Man"), ("krampus", "Mini Krampus"), ("gingerdead", "Gingerdead Man")];

pub fn start() {
    let s = SEASON.store();
    if !s.all_ready("pets_") { SEASON.info("[ColdCase] winter pets wait for their asset package"); }
    s.when_ready("pets_", || SEASON.step("Pets", hand_over));
}
/// `object[] { key, name, byte[] sheet, string layout, "pet_Crewmate", null }` for each.
fn hand_over() {
    let l = ff::list();
    let mut n = 0;
    for (key, name) in PETS {
        let (Some(sheet), Some(layout)) = (SEASON.read(&format!("pets.pet_{key}.png")), SEASON.read(&format!("pets.pet_{key}.json"))) else { SEASON.warn(format!("[ColdCase] pet {key}: resources missing")); continue };
        let text = |s: &str| Managed::text(s);
        ff::push(&l, &ff::array(&[&text(key), &text(name), &ff::bytes(&sheet), &text(&String::from_utf8_lossy(&layout)), &text("pet_Crewmate"), &Managed::NULL]));
        n += 1;
    }
    host::set_data("UTSPets.External", &ff::to_array(&l));
    SEASON.info(format!("[ColdCase] {n} winter pet(s) handed to the pet tab"));
}
