//! The entry points. Name of the loader, beginnings of the crate names, start.
il2::rustmods! {
    #[cfg(feature = "tor")]
    "TheOtherRoles" ["tor_"] => tor_main::load;
    "UsefulTORStuff" ["ff_"] => ff_main::load;
    "UnknownsCollection" ["uc_"] => uc_main::load;
    "UnknownsSmokescreen" ["smokescreen::"] => smokescreen::load;
    "HostFixPlugin" ["hosttools::"] => hosttools::load;
    #[cfg(feature = "atlas")]
    "UnknownsAtlas" ["atlas_"] => atlas_main::load;
    #[cfg(feature = "chance")]
    "TOR-ChanceModifier" ["chance::"] => chance::load;
    #[cfg(feature = "hw")]
    "UnknownsHalloween" ["hw_"] => hw_main::load;
    #[cfg(feature = "cc")]
    "UnknownsColdCase" ["cc_"] => cc_main::load;
    #[cfg(feature = "nightfall")]
    "Nightfall" ["nightfall::"] => nightfall::load;
}
