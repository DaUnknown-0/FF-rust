//! The built-in music: 33 kinds, 84 versions. Made from MusicCatalog.cs, which `Assets/arena/build_uts_music.py` writes; do not edit by hand.
use crate::music_library::{Kind, Version};

const fn v(key: &'static str, title: &'static str, size: u64, sha256: &'static str, best: bool) -> Version { Version { key, title, size, sha256, best } }
const fn k(key: &'static str, style: &'static str, versions: &'static [Version]) -> Kind { Kind { key, style, versions } }

pub static KINDS: &[Kind] = &[
    k("synthwave", "Synthwave", &[
        v("synthwave-b", "Neon Highway", 574688, "c258e3c1466aa1d3421c54596e2c3ecf7e1d64bc2f923638c1233222c66e9592", true),
        v("synthwave-a", "Neon Draft", 585091, "542911479eb058564c8b448dffbaad910aef63e38fb1e7eb55fed934cc563a53", false),
        v("synthwave-c", "Midnight Overdrive", 564377, "a105c16330590b55c3c8c99c8d7c792ce93f401e427c0db55b63d7e6289017c4", false),
    ]),
    k("chiptune", "Chiptune", &[
        v("chiptune-a", "Pixel Panic", 440264, "574ea73881efbb9a12d68a1425bfe080a2570a0f20b5f63c1857a0e0a0f135f0", true),
        v("chiptune-b", "Pixel Panic II", 490393, "0001fb65e54d8ee3ed738c1a30f172e4a22c06b9ac3218530909a7c725f67624", true),
        v("chiptune-c", "Pixel Panic III", 457842, "1a60e1d6d3b009d31b9cc6b1efd85062c33bc2aa5293db05d60ed706b64edf96", false),
    ]),
    k("lofi", "Lo-Fi", &[
        v("lofi-a", "Slow Lobby", 807779, "9b721a9a42a9438e5b87afc2cf2b532a136b7cea5b5225f3d528a8da6b39b0d2", true),
        v("lofi-c", "Waiting Room Rain", 737282, "ac1d10a870cc84e19ffbf83311e5e644e6c423e4e2f45bc432d4b05c7f74fb87", true),
    ]),
    k("horror", "Horror", &[
        v("horror-b", "Vigil", 558348, "7578f1bdd5889c342ff377a1fe9da584bd5fe8f28243d4a37ecaf9fd107731cf", true),
        v("horror-d", "Quiet Before", 303650, "3eedd0ddb60c99a9007420f3c0c1ef9ce799b5916483206c9841152fd6a264c9", true),
    ]),
    k("space", "Space Ambient", &[
        v("space-a", "Orbit Drift", 532637, "344892e3d0167b892ccb931211f3f2c32c40f0ce1033854ec086340b297d5dfa", true),
        v("space-b", "Adrift", 581897, "a120e29c2e0c5e03a7d5ab523095260aa1952e86d220fdd0e2c591d3fb508485", true),
        v("space-c", "Drifting Past Cygnus", 609134, "8b3f777b8c6ac612c66bfa5715e1961a4209055610bbd428cec8a2aacbda46a6", true),
    ]),
    k("dnb", "Drum & Bass", &[
        v("dnb-b", "Pressure Drop", 615093, "f8a2d760d13406ceeec303211d1682830fd73dd71c9a555714708b27c8038805", true),
        v("dnb-a", "Fast Pick", 659948, "5fa8dd84a605b251acf1d47272558cbd2f7d530fcb2b411f4fdd8cb89e8d2b8c", false),
        v("dnb-c", "Redline Protocol", 535987, "d14f9399af862c38df5281605ab296834c5851e757b74a07150f465987ef9334", false),
    ]),
    k("noir", "Noir Jazz", &[
        v("noir-c", "Case of the Quiet Traitor", 558494, "e7517d36f7e4cf3271efc997daaf3ecc6ac36c688534b53b7ae8577631eea0cb", true),
        v("noir-a", "Night Detective", 578670, "8359fdf14013534ba5d264be1a41f41e36dad9d26ae95925a62ecfca937e5ab3", false),
    ]),
    k("epic", "Epic", &[
        v("epic-c", "The Weight of the Vote", 533799, "9835996dcf49949cbd073ac7cc146fac9253842e75e33db70b84f2ed1a13fdbd", true),
        v("epic-b", "The Verdict", 474996, "caa3cd85bc73e4f75cf7f424109448c58a365fc38aff4eff0fbc3f4265c1460e", false),
        v("epic-a", "Final Vote", 554145, "508f60589080b460f7d0098b65108e6844bc54a1b0782f588ffa75f6c671d6d2", false),
    ]),
    k("lounge", "Lounge", &[
        v("lounge-d", "Hold Music Lounge", 613869, "bc8fb8b23333ca14c95977e73e3aa13c45116d00765901a3481e48f970367927", true),
        v("lounge-a", "Please Hold", 542569, "71bca950295ed043bd9b23bf9553ecc3f0dd78420a2758e4cf8a9b72849513d9", false),
    ]),
    k("waltz", "Music Box Waltz", &[
        v("waltz-b", "Porcelain", 552846, "981877ecba4731576068aba16ad37cc95a916040e32756b0865329c93fa23473", true),
        v("waltz-a", "Porcelain Waltz", 470145, "986cb77f38feb4f4a3c526d550416eaf523ad3ff71bf42361757a80ac8f7ca0c", false),
        v("waltz-c", "Porcelain Waltz II", 560242, "2284f7e7ccab027a5d80316f0707bb0c6a8e5605f8855162cdb5661accf448b5", false),
    ]),
    k("chase", "Chase", &[
        v("chase-b", "Don't Look Back", 897768, "dbcdf1491243c6ee974860dca5c543d96472c196eacedde468d422aae9cbd690", true),
        v("chase-c", "Do Not Look Back", 538777, "752a9acfea4b9a4c7cb11e655643fb0b4690760482cf5cf86b5fcbde956699ea", true),
        v("chase-d", "Don't Look Back II", 499483, "d3193d727178d0b8e0d36a4a563a53561fc7564c538ee161748f6a99f26a6ae3", false),
    ]),
    k("lantern", "Calm", &[
        v("lantern-b", "Small Light", 499408, "9434fd76d87e3c55c4ae5bed9e0b06c3b073eb2dcd281968363d5049439918f5", true),
        v("lantern-d", "Lantern Light", 383765, "f8931ba1bf3e64110a3c0171234bd7ca4dece3e028b31e4e4305389fa6362e17", true),
        v("lantern-a", "Last Lantern", 485821, "8baad533fd1294e4cd084ef6f3ee2cceb0587a7e40a99d3fc7380aa9b539cd48", false),
    ]),
    k("tiptoe", "Sneaky", &[
        v("tiptoe-a", "Tiptoe Suspects", 566949, "6acb4d8c52ddf6f506cf14755fc55256fbbf2b0af015f95b2829dcd6be16058b", true),
    ]),
    k("eswing", "Electro Swing", &[
        v("eswing-b", "Suspects on the Dancefloor", 564114, "21fb879d4f5e3091a618e8f782e7adeb14a785a6d64490a07a2957261733e27e", true),
        v("eswing-a", "Sus Swing", 522254, "2408db76f1486a91adf24883a343de5400c5c0ad608b6242b2ea8acda533d423", false),
        v("eswing-c", "Suspects at the Soiree", 581953, "c9b4d12aef5a7c5cc23573d5f1c57ba1fb088d6f523ab751fa4f8b284c1151de", false),
    ]),
    k("redalert", "Percussion Chase", &[
        v("redalert-a", "Red Alert", 479301, "aaa8b9abe112447760e38daa9e5281066e46abfbc2fa68f552b28a96d21673e6", true),
        v("redalert-b", "Red Alert II", 701577, "2ec214f11fdcf69e0217a80ab622449f4d67c8290633b2a53f560c03534d0800", true),
        v("redalert-c", "Drums of Alarm", 630871, "913d43727d8b3fd235eb0b6e2369abe7a3cce4c226c91c8ce5052a3abe26e58a", false),
    ]),
    k("ventrush", "Electro Chase", &[
        v("ventrush-b", "Vent Run", 579686, "733de789a2aa0c8035c4db3ad84c8b790b9da7fd85c0e4e6ded4cd86f5981575", true),
        v("ventrush-a", "Vent Rush", 603516, "39072da161c656d8ebdc672151eb7e67034b98a43ee6bdcc6829ff612a50e8e7", false),
        v("ventrush-c", "Through the Vents", 536714, "8bd88500594ac0874f0bb69f8ca977fa3150d5910d3e7feb60d32c1d9f376f29", false),
    ]),
    k("countdown", "Thriller", &[
        v("countdown-b", "Zero Hour", 564936, "79fcb989cd4331e07b7c1c205203f9a24f894584208fa8ec5ee3e13aff32e1fd", true),
        v("countdown-c", "Last Minutes", 622067, "3e4bf4a84e17d128603ea9bce1cd81aac9f247bfd33f90dc3b8200532bd1282a", false),
        v("countdown-a", "Countdown", 525350, "2999547c11b4f6014e14b1488f8f61d4d2995684b55b75f8226fe114ac1f4a02", false),
    ]),
    k("meeting", "March", &[
        v("meeting-b", "Emergency Session", 572489, "4f422113ff9088560a71832d19df9bc0a3a2e5afcc70f0da7ecb31cf33e50ad7", true),
        v("meeting-a", "Emergency Meeting", 519926, "e8339f59a5e645ba5babe942ba60796d905d614d2de414d2262e88c9aa02d4ae", false),
    ]),
    k("corridor", "Creeping Horror", &[
        v("corridor-a", "Dark Corridor", 494040, "707307ae8441a1414de4c4c64be5bb209378d7ab726de59ee082d7089b96dac2", true),
        v("corridor-b", "Something Waits", 525825, "da9ab8da1b26bb45f8b4e81127195ced00cbf6d710c40b7e512ec180c2c56b89", true),
        v("corridor-c", "The Long Hallway", 647256, "3fff8cf8f5684aad1bd494002a0d31c3f39ae076561c28187d409e4d3a656160", false),
    ]),
    k("carnival", "Spooky Carnival", &[
        v("carnival-a", "Haunted Carnival", 543334, "9d5ac22ab4b5f5cdcedd47158e2c4af3c8a7ffbfa67e4979b37171cd3e3f94b8", true),
        v("carnival-b", "Midnight Midway", 561708, "8fa24aaceb000efb5f9edbeb2b6060cb6d784bf1e6a438a9158509c9a929d8ad", true),
    ]),
    k("graveyard", "Spooky Funk", &[
        v("graveyard-a", "Graveyard Groove", 526249, "ee75509ea233ea2e3ca0371fc90f1b1ad32364d7108b82232b1993723fea0957", true),
        v("graveyard-b", "Boneyard Boogie", 566124, "3f1ac8c541e578097ca04198c78967466775b027f57a1e502fdded89a9b2fb7a", true),
        v("graveyard-c", "Graveyard Shift Party", 611945, "46da7f61c73f72db224ffb771f3bd9fdb238a676bca08535bae283c008c84403", true),
        v("graveyard-d", "Graveyard Groove II", 518937, "d75aeb0832d144335060aa1965ffcaad9ad3cad76a0f46746b7774aa8f988293", true),
    ]),
    k("polar", "Ice Ambient", &[
        v("polar-b", "White Silence", 546528, "5ce40b7df0c989053d703805843d6974ec481212f53426d0d41124f6e5aa4804", true),
        v("polar-a", "Polar Station", 521101, "36338b449b82cf51c34b4736ada69a31d8d14e332185d8b88accafed9e1fa5f7", false),
        v("polar-c", "Station Ice", 632852, "646dcbc29fd4634f4c8e636d238896f110eccd2d323178f9debe22a18d3bea69", false),
    ]),
    k("taskforce", "Synthpop", &[
        v("taskforce-a", "Task Force", 528618, "c672eaaf8c30fb1b9ed0559e0bc6f453ff630ea5a07bbd21ea36c223cd5d6a8b", true),
        v("taskforce-b", "On Task", 552978, "17797bd8ba2f1f686ea191143937053d8fdd3e17f04287f8f2d997cf3201ba04", true),
    ]),
    k("arcade", "Chiptune Chase", &[
        v("arcade-a", "Arcade Escape", 450983, "7da9be179cfdc82b70b88e42f8ba92613ef789a371e12b7b926a67e1e8204449", true),
        v("arcade-c", "High Score Pursuit", 494258, "c9ca3e548e4eaa28cd3d58cbd0f9f7746735d263d287cdae27cf9405e5a895b2", true),
    ]),
    k("goingdown", "Jazz Funk", &[
        v("goingdown-a", "Going Down", 606106, "fbd666ff799e6a478f392bc78adc3cb7f81719b24b9efac38f3928743a17d94d", true),
        v("goingdown-b", "Going Down II", 645792, "82da013c81a65164da33c699a79f0265fe58f349ebc1c1da43f8876224f4572c", true),
        v("goingdown-d", "Going Down III", 600107, "1cca635ffa8366851917cfc6236ed62e699c45bf2cb7fc7135357daa6f8aa5ed", true),
    ]),
    k("breakneck", "Rock Chase", &[
        v("breakneck-a", "Breakneck", 551874, "5e2c89fed5e90c6c5ef9a8765c7643db7abb0c021a667e387686e4b1dbb758ce", true),
        v("breakneck-b", "Here We Go", 550496, "6ae93d3b10183f7a85914ec05b0e5bea37f716b6c6e18afc970deaffe473ef4c", true),
    ]),
    k("afterglow", "Piano Ballad", &[
        v("afterglow-d", "Afterglow", 355760, "29e980fcfd036302264248fae4321db0960debad6d9f7ccf6e78ab1abc6341f6", true),
        v("afterglow-a", "Afterglow II", 442391, "c1a0c913c76b4a068b4715d1430d727b9b20fe33e446b59c31d366348c06ea0c", false),
        v("afterglow-b", "Afterglow III", 492593, "e4b0a810a60512b4d52d3be0c5e3c6da4683550c9c6b54e76c23c93485247bda", false),
    ]),
    k("shopsopen", "Shop Radio", &[
        v("shopsopen-a", "Shop's Open", 562043, "e7f6a58410d6f20ef54b79ed4cde6741b9fa6d7fdf6692dd1c03c0601bae61b2", true),
        v("shopsopen-b", "Open for Business", 670349, "fc1857a1c21e5d77b299394a724a697e644e125fb8dc70eb1a2af3d17e21b881", true),
    ]),
    k("shaft", "Mine Chase", &[
        v("shaft-b", "Headlamp Run", 582509, "ab50b5c5a4b906e44cbbc99a1b12f590357204cb67c91c829b21ea14fbedae76", true),
    ]),
    k("pages", "Library", &[
        v("pages-a", "Quiet Pages", 509417, "c4209a48453a9965fbed3d26550c563829644419b30740c2048624b144533dac", true),
        v("pages-b", "Between the Shelves", 472253, "bfbb851a1f855643c37e8cd0babf6d205ec47d1930099464f58589041399c4d2", true),
    ]),
    k("opensky", "Departure", &[
        v("opensky-a", "Open Sky", 495489, "8274349208a2443106bae882a8152744820803bf7218b73e97ec79e172b90989", true),
        v("opensky-b", "Into the Clearing", 579193, "e986e3d857acedc291d286c7d77ee1ef4f210b06be5961ae75259458ee73e7a5", true),
    ]),
    k("spelljig", "Folk Jig", &[
        v("spelljig-e", "Quicksilver Reel", 766010, "5d76cbd6e6694b0a9517820eb929f25bac93774bba1247c5ecd042ebb689afd0", true),
        v("spelljig-a", "Through the Ward", 694420, "26e7288ec72f6a4f84fa957dfde3c88daa5eb5a867a547fc4c20fcc08afb6651", false),
        v("spelljig-c", "Ashen Reel Dance", 884820, "141cda5892d39eb555a3fee93390db85019e09ffb83e0febbd448ba83e6dd2cc", false),
    ]),
    k("operaburst", "Opera Burst", &[
        v("operaburst-b", "Hollow Crown", 757473, "edabf59052c858f507498778ca2ddde7e5a2c6dce72fc4a59976f21ccbe3c3fd", true),
        v("operaburst-c", "Ember Hymn", 841127, "3bb143307dee88181e48b089ad3589abe30c6502573846fff9aa0713889ef5f8", false),
        v("operaburst-a", "Trusted Faces", 798156, "ae2f5259820765ba3042ee7629af905a33a5df954382137cc87bdddb56daa201", false),
    ]),
];
