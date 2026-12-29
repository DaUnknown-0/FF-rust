//! The rendered films before the roles of Krampus Market and of the winter manor, played by Atlas (C# WinterMapIntro, WinterManorIntro).
use atlas_base::maps::Reader;
use atlas_show::{cinematic, film};
use cc_base::STORE;
use std::rc::Rc;
use cc_base::prelude::*;

/// The maps that have one; the entries of its package `intro_<map>.hwp` are called `intro.<map>.<name>`.
const WITH: [&str; 2] = [crate::maps::MARKET, crate::maps::MANOR];

pub fn register(key: &'static str) {
    if !WITH.contains(&key) { return; }
    cinematic::register(key, move || {
        if STORE.exists(&format!("intro.{key}.meta.json")) {
            let files: film::Files = Rc::new(move |name: &str| { let p = STORE.place(&format!("intro.{key}.{name}"))?; Some(Box::new(move || p.read()) as Reader) });
            return Some(files);
        }
        // a film somebody put there by hand, as in C#
        film::pack(&STORE.folder().join("intro").join(format!("{key}_intro.cine")))
    });
    info!("[ColdCase/Intro] intro registered for '{key}'");
}
