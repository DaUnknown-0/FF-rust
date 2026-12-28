//! The entry points. Name of the loader, beginnings of the crate names, start.
il2::rustmods! {
    "UsefulTORStuff" ["ff_"] => ff_main::load;
    "UnknownsCollection" ["uc_"] => uc_main::load;
    "UnknownsSmokescreen" ["smokescreen::"] => smokescreen::load;
    "HostFixPlugin" ["hosttools::"] => hosttools::load;
    #[cfg(feature = "atlas")]
    "UnknownsAtlas" ["atlas_"] => atlas_main::load;
}
