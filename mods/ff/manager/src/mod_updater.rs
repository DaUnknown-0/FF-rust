//! Looks for a newer release of one mod, offers it in the main menu and installs it. One `UpdaterCore` runs for this mod and one for
//! every installed mod without an updater of its own (`uts_updater`).
//!
//! With the Mod Manager on, this shows nothing itself. With it off: a button in the main menu, the release notes as an announcement,
//! and the game's own popup with the progress. Nothing is ever shown outside the main menu.
use crate::mod_catalog::CatalogEntry;
use crate::plugin_download::{self, Job};
use crate::release_feed::{self, Release};
use crate::{mod_manager_core, rust_switch, rust_update, uts_updater};
use ff_base::prelude::*;
use ff_base::version::{show_test_versions, Version};
use il2::meta::{field_offset, ClassRef};
use il2::{api, obj::Ref};
use std::rc::Rc;

pub struct Setup {
    pub entry: &'static CatalogEntry,
    /// The version that is running
    pub running: Version,
    /// Colour and place of the button in the main menu
    pub color: Color, pub anchor: Vector2,
    /// Number of the announcement, one per mod
    pub number: i32,
    /// Several mods may have an announcement at the same start: wait this long first, and this long after the previous one closed.
    pub delay: f32, pub settle: f32,
}
impl Setup { /** Runs in Rust: its releases lie in another repository */ fn rust(&self) -> bool { rust_switch::is_rust(self.entry.guid) } }
pub struct UpdaterCore {
    rust: bool, setup: Setup, agent: String, releases: RefCell<Vec<Release>>,
    checking: Cell<bool>, completed: Cell<bool>, announced: Cell<bool>,
    state: Cell<i32>, progress: Cell<f32>, button: Held<GameObject>,
}
/// Texts of the popup.
enum Say<'a> { Updating, Downloading(&'a str), Copying, Done, Failed }

impl UpdaterCore {
    pub fn new(setup: Setup) -> Rc<UpdaterCore> {
        Rc::new(UpdaterCore { rust: setup.rust(), agent: format!("{}/{}", setup.entry.repo, setup.running), setup, releases: RefCell::default(), checking: Cell::new(false), completed: Cell::new(false), announced: Cell::new(false), state: Cell::new(0), progress: Cell::new(0.0), button: Held::new(GameObject::NULL) })
    }
    /// Once.
    pub fn start(self: &Rc<Self>) {
        let dll = self.setup.entry.write_path();
        std::thread::spawn(move || plugin_download::clean_up(&dll));
        self.check();
    }

    // ---- what the Mod Manager asks
    /// 0 nothing, 1 downloading, 2 installed (restart needed), 3 failed
    pub fn state(&self) -> i32 { self.state.get() }
    pub fn progress(&self) -> f32 { self.progress.get() }
    pub fn check_completed(&self) -> bool { self.completed.get() }
    pub fn releases_loaded(&self) -> bool { !self.releases.borrow().is_empty() }
    pub fn has_update(&self) -> bool { self.update().is_some() }
    pub fn release_notes(&self) -> String { release_feed::target(&self.releases.borrow(), self.stable()).map(|r| r.notes.clone()).unwrap_or_default() }
    pub fn has_channel_release(&self, stable: bool) -> bool { self.channel_release(stable).is_some() }
    pub fn install_update(self: &Rc<Self>) { self.install(self.update(), true) }
    pub fn install_channel(self: &Rc<Self>, stable: bool) { self.install(self.channel_release(stable), true) }

    fn stable(&self) -> bool { release_feed::stable(&self.releases.borrow(), self.rust, show_test_versions()) }
    fn target(&self, stable: bool, fits: impl Fn(std::cmp::Ordering) -> bool) -> Option<Release> { release_feed::target(&self.releases.borrow(), stable).filter(|r| r.version.is_some_and(|v| fits(release_feed::compare(v, self.setup.running)))).cloned() }
    fn update(&self) -> Option<Release> { self.target(self.stable(), |o| o.is_gt()) }
    fn channel_release(&self, stable: bool) -> Option<Release> { self.target(stable, |o| o.is_ne()) }

    pub fn check(self: &Rc<Self>) {
        if self.checking.replace(true) { return; }
        self.completed.set(false);
        let (me, e, agent, rust) = (self.clone(), self.setup.entry, self.agent.clone(), self.rust);
        task::spawn(async move {
            // a failed re-check keeps the list of the last good one
            match kit::work(move || if rust { rust_update::load(e, &agent) } else { release_feed::load(e.owner, e.repo, e.asset, &agent) }).await.and_then(|r| r) {
                Ok(list) => *me.releases.borrow_mut() = list,
                Err(err) => warning!("[Updater] {}: release check failed ({err}).", e.name),
            }
            me.completed.set(true);
            me.checking.set(false);
            // on a slow line the main menu is there before the answer
            if uts_updater::main_menu().alive() { me.offer(); }
        });
    }

    // ---- install
    /// `quiet`: the Mod Manager shows the progress itself, otherwise the game's popup does.
    fn install(self: &Rc<Self>, release: Option<Release>, quiet: bool) {
        let Some(release) = release.filter(|_| self.state.get() != 1) else { return };
        self.state.set(1);
        self.progress.set(0.0);
        let (me, e) = (self.clone(), self.setup.entry);
        task::spawn(async move {
            // The popup is decoration: without it the update goes on unseen.
            let popup = if quiet { GenericPopup::NULL } else { guard(|| me.open_popup()).unwrap_or_else(|err| { warning!("[Updater] no popup ({err}), updating without it."); GenericPopup::NULL }) };
            let target = e.write_path();
            let job = Job { owner: e.owner.into(), repo: e.repo.into(), tag: release.tag.clone(), asset: e.asset.into(), size: release.file.unwrap_or(0), target: target.clone(), agent: me.agent.clone() };
            let mut shown = 0;
            let bar = |p: f32| {
                me.progress.set(p);
                let n = (p * 10.0).ceil() as usize;
                if n == shown { return; }
                shown = n;
                let bar = "\u{25A0}".repeat(n) + &"\u{25A1}".repeat(10 - n);
                me.say(popup, if p < 1.0 { Say::Downloading(&bar) } else { Say::Copying });
            };
            let done = if me.rust { let (r, agent) = (release.clone(), me.agent.clone()); plugin_download::run(move |p| rust_update::install(e, &r, &agent, p), bar).await } else { job.run(bar).await };
            match &done {
                Ok(()) if me.rust => { info!("[Updater] {} {} in Rust is ready for the next start.", e.name, release.tag); plugin_download::remember(&target, release.version.unwrap_or_default()); }
                Ok(()) => { info!("[Updater] {} {} installed: {} (restart needed).", e.name, release.tag, target.display()); plugin_download::remember(&target, release.version.unwrap_or_default()); }
                Err((fault, why)) => error!("[Updater] {} {}: update failed, the previous version stays ({fault:?}: {why}).", e.name, release.tag),
            }
            me.state.set(if done.is_ok() { 2 } else { 3 });
            me.say(popup, if done.is_ok() { Say::Done } else { Say::Failed });
            if popup.alive() { popup.transform().GetChild(2).gameObject().SetActive(true); }
        });
    }
    fn open_popup(&self) -> GenericPopup {
        let popup = instantiate_free(TwitchManager::Instance().TwitchPopup());
        let t = popup.TextAreaTMP();
        t.set_fontSize(t.fontSize() * 0.7);
        t.set_enableAutoSizing(false);
        popup.Show("");
        popup.transform().GetChild(2).gameObject().SetActive(false); // its close button, back at the end
        self.say(popup, Say::Updating);
        popup
    }
    fn say(&self, popup: GenericPopup, what: Say) {
        if !popup.alive() { return; }
        popup.TextAreaTMP().set_text(self.named(match what {
            Say::Updating => tr("uts.updater.updating_wait"), Say::Downloading(bar) => trf("uts.updater.downloading_progress", &[&bar]), Say::Copying => tr("uts.updater.download_complete"),
            Say::Done => tr("uts.updater.update_success"), Say::Failed => tr("uts.updater.update_failed"),
        }).as_str());
    }
    /// The texts are written for this mod and name it in full.
    fn named(&self, text: String) -> String { let n = self.setup.entry.name; if n == ff_base::NAME { text } else { text.replace("TOR - Forgotten Fixes", n).replace("TOR - FORGOTTEN FIXES", &n.to_uppercase()) } }

    // ---- main menu, only with the Mod Manager off
    pub fn offer(self: &Rc<Self>) {
        let Some(release) = self.update() else { return };
        if matches!(self.state.get(), 1 | 2) || self.button.get().alive() || mod_manager_core::is_mod_manager_enabled() { return; }
        let Some(template) = GameObject::Find("ExitGameButton").live() else { return };
        let made = instantiate_free(template);
        self.button.set(made);
        made.get::<AspectPosition>().set_anchorPoint(self.setup.anchor);
        let press = made.get::<PassiveButton>();
        press.set_OnClick(Button_ButtonClickedEvent::new());
        let (me, r) = (self.clone(), release.clone());
        UnityEvent(press.OnClick().0).AddListener(unity_action(move || { made.SetActive(false); me.install(Some(r.clone()), false); }));
        let label = made.get_in_children::<TMP_Text>(false);
        let caption = self.named(tr("uts.updater.button_label"));
        task::spawn_while(move || label.alive(), task::lerp(0.1, move |_| label.SetText_String_Boolean(caption.as_str(), true))); // its translator writes the old text once more
        let color = self.setup.color;
        press.OnMouseOut().AddListener(unity_action(move || label.set_color(color)));
        press.OnMouseOver().AddListener(unity_action(move || label.set_color(Color::WHITE)));
        label.set_color(color);

        if self.announced.replace(true) { return; }
        // the release notes may mention this mod, so only the frame is renamed
        let text = self.named(trf("uts.updater.announcement_new_update", &[&release.tag, &"\u{1}"])).replace('\u{1}', &release.notes);
        let (short, title) = (self.named(tr("uts.updater.announcement_short_title")), self.named(tr("uts.updater.announcement_default_title")));
        task::spawn(self.clone().announce(text, short, title, release.date));
    }

    /// Shows a text in the game's announcement window, after all others.
    pub async fn announce(self: Rc<Self>, text: String, short: String, title: String, date: String) {
        let open = || UObject::find::<AnnouncementPopUp>(false).alive();
        task::wait(self.setup.delay).await;
        let mut left = 60.0;
        while left > 0.0 {
            while left > 0.0 && open() { task::wait(0.25).await; left -= 0.25; }
            task::wait(self.setup.settle).await;
            if !open() { break; } // otherwise another mod's came first
            left -= self.setup.settle;
        }
        let Some(menu) = UObject::find::<MainMenuManager>(true).live() else { return };
        let Some(template) = menu.announcementPopUp().live().or_else(|| UObject::find::<AnnouncementPopUp>(true).live()) else { return };
        let window = instantiate_free(template);
        // the copy brings along the entries of a list that was already shown, they would lie under ours
        for e in window.all_in_children::<AnnouncementPanel>(true).iter() { if !e.same(window.ErrorPanel()) && !e.same(window.AnnouncementPanelPrefab()) { UObject::Destroy(e.gameObject()); } }
        window.gameObject().SetActive(true);
        let (id, number) = (format!("{}Update", self.setup.entry.repo), self.setup.number);
        let date = if date.is_empty() { format!("{} 00:00:00", kit::Clock::now().date()) } else { date };
        task::spawn_while(move || menu.alive() && window.alive(), task::lerp(0.1, move |p| {
            if p != 1.0 { return; }
            // the window draws the player's own list: ours for a moment, then theirs again, whatever happens
            let player = DataManager::Player().Announcements();
            let own = player.allAnnouncements();
            player.set_allAnnouncements(empty_like(own));
            let r = guard(|| {
                window.Init(false);
                player.SetAnnouncements(announcement(&id, number, &title, &short, &text, &date));
                window.CreateAnnouncementList();
                window.UpdateAnnouncementText(number, false);
                if let Some(first) = window.visibleAnnouncements().iter().next() { UnityEvent(first.PassiveButton().OnClick().0).RemoveAllListeners(); }
            });
            player.set_allAnnouncements(own);
            if let Err(e) = r { warning!("[Updater] announcement: {e}"); }
        }));
    }
}

// ---- `Announcement` is a struct with references, which the bindings do not have

fn empty_like(list: Obj) -> Obj { unsafe { let o = api::object_new(api::object_get_class(list.0)); api::runtime_object_init(o); Obj(o) } }
/// Announcement[1]
fn announcement(id: &str, number: i32, title: &str, short: &str, text: &str, date: &str) -> Obj {
    static C: ClassRef = ClassRef::new("Assembly-CSharp.dll\0", "Assets.InnerNet\0", "Announcement\0");
    const HEAD: usize = 8; // of an object, field offsets count from there
    const DATA: usize = 16; // of an array
    let a = Obj(unsafe { api::array_new(C.get(), 1) });
    let at = |field: &str| unsafe { (a.0 as *mut u8).add(DATA + field_offset(C.get(), field) - HEAD) };
    for (field, v) in [("Id\0", id), ("Title\0", title), ("SubTitle\0", ""), ("ShortTitle\0", short), ("Text\0", text), ("Date\0", date)] { unsafe { api::gc_wbarrier_set_field(a.0, at(field) as _, Str::new(v).ptr()) }; }
    unsafe { (at("Number\0") as *mut i32).write(number) };
    a
}
