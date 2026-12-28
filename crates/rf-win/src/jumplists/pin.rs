//! Pinning an entry to an app's jump list and taking it off again, as the taskbar's own list does with the pin at the end of a row.
//!
//! The pin is Windows' own: it is made by the shell's automatic-destinations object, the one Explorer uses, so the taskbar and the dock
//! show the same pins. The file is never written by hand. Windows does not document the object (`IApplicationDestinations` can only
//! remove, and `ICustomDestinationList` is the app's own); Open-Shell has used the same two interfaces since Windows 7. Each is asked
//! for by its exact id: Microsoft gave the second one a new id when a method changed, so a Windows with yet another shape refuses the
//! question and [`available`] says no, and nothing is called through a wrong table.
//!
//! The item handed over is the one the list itself holds (the link out of the app's own category, the document out of Recent), not one
//! put together from what the menu shows: a link carries more than the menu keeps (its title, its icon, its description).

use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IBindCtx};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName};
use windows::core::{BOOL, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR};

use super::custom::{self, CategoryKind};
use super::lnk::{self, LinkFacts, RealDisk, Role};
use super::{AppKey, BUDGET, Backend, JumpTarget, Real, appid, pin_key};

const AUTOMATIC_DESTINATION_LIST: GUID = GUID::from_u128(0xf0ae1542_f497_484b_a175_a20db09144ba);

/// `PinItem`'s index: at the end of the pins, or not among them any more.
const PIN_LAST: i32 = -1;
const UNPIN: i32 = -2;

/// `GetList`'s first argument.
const PINNED: i32 = 0;
const RECENT: i32 = 1;
const FREQUENT: i32 = 2;

/// More than any list holds: an entry is looked for in the whole list, not in the part the menu shows.
const WHOLE_LIST: u32 = 1000;

#[windows::core::interface("bc10dce3-62f2-4bc6-af37-db46ed7873c4")]
unsafe trait IAutomaticDestinationList: IUnknown {
    fn initialize(&self, app_id: PCWSTR, link: PCWSTR, reserved: PCWSTR) -> HRESULT;
    fn has_list(&self, has: *mut BOOL) -> HRESULT;
    fn get_list(&self, which: i32, most: u32, iid: *const GUID, out: *mut *mut c_void) -> HRESULT;
    fn add_usage_point(&self) -> HRESULT;
    fn pin_item(&self, item: *mut c_void, index: i32) -> HRESULT;
}

/// The same object since Windows 10 build 10547: `GetList` takes flags.
#[windows::core::interface("e9c5ef8d-fd41-4f72-ba87-eb03bad5817c")]
unsafe trait IAutomaticDestinationList2: IUnknown {
    fn initialize(&self, app_id: PCWSTR, link: PCWSTR, reserved: PCWSTR) -> HRESULT;
    fn has_list(&self, has: *mut BOOL) -> HRESULT;
    fn get_list(&self, which: i32, most: u32, flags: u32, iid: *const GUID, out: *mut *mut c_void) -> HRESULT;
    fn add_usage_point(&self) -> HRESULT;
    fn pin_item(&self, item: *mut c_void, index: i32) -> HRESULT;
}

enum List {
    First(IAutomaticDestinationList),
    Second(IAutomaticDestinationList2),
}

impl List {
    /// The object, not yet told whose list it is. COM, on the shell thread (like everything in this impl).
    fn create() -> windows::core::Result<List> {
        crate::shell::ensure_com();
        unsafe {
            let any: IUnknown = CoCreateInstance(&AUTOMATIC_DESTINATION_LIST, None, CLSCTX_INPROC_SERVER)?;
            any.cast().map(List::Second).or_else(|_| any.cast().map(List::First))
        }
    }

    fn of(app_id: &str) -> windows::core::Result<List> {
        let list = List::create()?;
        let id = crate::wide::wide(app_id);
        let (id, none) = (PCWSTR(id.as_ptr()), PCWSTR::null());
        unsafe {
            match &list {
                List::First(l) => l.initialize(id, none, none),
                List::Second(l) => l.initialize(id, none, none),
            }
            .ok()?;
        }
        Ok(list)
    }

    fn entries(&self, which: i32) -> Vec<(IUnknown, LinkFacts)> {
        let mut out: *mut c_void = std::ptr::null_mut();
        unsafe {
            let got = match self {
                List::First(l) => l.get_list(which, WHOLE_LIST, &IObjectCollection::IID, &mut out),
                List::Second(l) => l.get_list(which, WHOLE_LIST, 1, &IObjectCollection::IID, &mut out),
            };
            if got.is_err() || out.is_null() {
                return Vec::new();
            }
            let all = IObjectCollection::from_raw(out);
            all.cast::<IObjectArray>().map(|a| lnk::entries_of(&a, WHOLE_LIST)).unwrap_or_default()
        }
    }

    /// The entry of one of the lists that is `key`.
    fn find(&self, which: i32, key: &str) -> Option<IUnknown> {
        self.entries(which).into_iter().find(|(_, f)| is(f, Role::Document, key)).map(|(item, _)| item)
    }

    fn pin(&self, item: &IUnknown, index: i32) -> windows::core::Result<()> {
        unsafe {
            match self {
                List::First(l) => l.pin_item(item.as_raw(), index),
                List::Second(l) => l.pin_item(item.as_raw(), index),
            }
            .ok()
        }
    }
}

fn is(f: &LinkFacts, role: Role, key: &str) -> bool {
    lnk::to_item(f, role, &RealDisk).is_some_and(|i| pin_key(&i.target) == key)
}

/// Whether this Windows lets an entry be pinned from outside Explorer. Asked once. Blocks: a worker thread.
pub fn available() -> bool {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    if let Some(known) = KNOWN.get() {
        return *known;
    }
    // (no answer in time is no answer: asked again with the next menu)
    let Some(answer) = crate::sta::call(BUDGET, || List::create().map(|_| ())) else { return false };
    if let Err(e) = &answer {
        log::info!("jumplists: entries cannot be pinned on this Windows ({e})");
    }
    *KNOWN.get_or_init(|| answer.is_ok())
}

/// Pins the entry with this target to the app's jump list, or unpins it. Blocks (disk, shell thread): a worker thread.
pub fn set_pinned(app: &AppKey, target: &JumpTarget, pinned: bool) -> anyhow::Result<()> {
    // the identity the list was read under (see `read_detailed`): another one would put the pin in a list nobody shows
    let found = appid::candidates(app.aumid.as_deref(), app.exe.as_deref(), &Real.known_folders()).into_iter().find_map(|c| {
        let stem = appid::file_stem(c.id);
        let own = Real.file(appid::CUSTOM_EXT, &stem);
        (own.is_some() || Real.file(appid::AUTOMATIC_EXT, &stem).is_some()).then_some((c.text, own))
    });
    let Some((app_id, own)) = found else { anyhow::bail!("the app has no jump list") };
    let target = target.clone();
    crate::sta::call_first(BUDGET, move || {
        let list = List::of(&app_id)?;
        let key = pin_key(&target);
        let (item, index) = if pinned {
            (to_pin(&list, own.as_deref(), &target, &key)?, PIN_LAST)
        } else {
            (list.find(PINNED, &key).ok_or_else(|| anyhow::anyhow!("the entry is not pinned"))?, UNPIN)
        };
        Ok(list.pin(&item, index)?)
    })
    .unwrap_or_else(|| Err(anyhow::anyhow!("the shell did not answer")))
}

/// The item to pin: the app's own link, else the document Windows lists, else (a document that left the list meanwhile) its path.
fn to_pin(list: &List, own: Option<&[u8]>, target: &JumpTarget, key: &str) -> anyhow::Result<IUnknown> {
    // a document is pinned as a document, also when the app listed it in a category of its own
    if let Some(path) = key.strip_prefix("f:") {
        if let Some(item) = list.find(RECENT, key).or_else(|| list.find(FREQUENT, key)) {
            return Ok(item);
        }
        let path = match target {
            JumpTarget::File(p) | JumpTarget::Link { program: p, .. } => p.as_path(),
            JumpTarget::Separator => Path::new(path),
        };
        let path = crate::wide::wide(path);
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None::<&IBindCtx>)? };
        return Ok(item.cast()?);
    }
    let blobs = own.map(|b| custom::parse(b).categories).unwrap_or_default();
    let blobs = blobs.into_iter().filter(|c| matches!(c.kind, CategoryKind::Named(_))).flat_map(|c| c.links);
    for blob in blobs {
        if let Some(link) = lnk::load(&blob)
            && is(&lnk::facts_of(&link), Role::Task, key)
        {
            return Ok(link.cast()?);
        }
    }
    list.find(RECENT, key).or_else(|| list.find(FREQUENT, key)).ok_or_else(|| anyhow::anyhow!("the entry is not in the list any more"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jumplists::{JumpList, read};
    use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink};
    use windows::core::w;

    /// A list as VS Code writes it: folders of its own category, each a link to the program with the folder in its arguments.
    fn write_list(app_id: &str, titles: &[&str]) -> windows::core::Result<()> {
        crate::shell::ensure_com();
        unsafe {
            let id = crate::wide::wide(app_id);
            let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
            list.SetAppID(PCWSTR(id.as_ptr()))?;
            let mut slots = 0;
            let _removed: IObjectArray = list.BeginList(&mut slots)?;
            let all: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
            let exe = crate::wide::wide(std::env::current_exe().unwrap().as_path());
            for t in titles {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.SetPath(PCWSTR(exe.as_ptr()))?;
                let args = crate::wide::wide(format!("--folder-uri \"file:///c%3A/{t}\"").as_str());
                link.SetArguments(PCWSTR(args.as_ptr()))?;
                let store: IPropertyStore = link.cast()?;
                store.SetValue(&PKEY_Title, &PROPVARIANT::from(*t))?;
                store.Commit()?;
                all.AddObject(&link)?;
            }
            list.AppendCategory(w!("Recent Folders"), &all)?;
            list.CommitList()
        }
    }

    struct Cleanup(String);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let stem = appid::file_stem(appid::app_id(&self.0));
            let Some(root) = appid::recent_root() else { return };
            let _ = std::fs::remove_file(root.join("AutomaticDestinations").join(format!("{stem}.{}", appid::AUTOMATIC_EXT)));
            let _ = std::fs::remove_file(root.join("CustomDestinations").join(format!("{stem}.{}", appid::CUSTOM_EXT)));
        }
    }

    fn titles(l: &JumpList) -> (Vec<&str>, Vec<&str>) {
        (l.pinned.iter().map(|i| i.title.as_str()).collect(), l.custom.iter().flat_map(|c| &c.items).map(|i| i.title.as_str()).collect())
    }

    /// Against Windows itself, in the list of an app that does not exist: the entry moves to Pinned, stays there once, and comes back.
    #[test]
    fn a_folder_of_the_apps_own_category_is_pinned_and_unpinned_in_windows_own_list() {
        let app_id = format!("RustyFiles.PinTest.{}", std::process::id());
        let _cleanup = Cleanup(app_id.clone());
        let id = app_id.clone();
        if let Err(e) = crate::sta::call(BUDGET, move || write_list(&id, &["one", "two", "three"])).unwrap() {
            // (recent items are switched off on this PC: there is no such list to pin in)
            assert_eq!(e.code().0 as u32, 0x8007_0005, "{e}");
            return;
        }
        assert!(available());
        let app = AppKey::from_aumid(app_id);
        let before = read(&app, 10);
        assert_eq!(titles(&before), (vec![], vec!["one", "two", "three"]));

        let two = before.custom[0].items[1].target.clone();
        set_pinned(&app, &two, true).unwrap();
        let pinned = read(&app, 10);
        assert_eq!(titles(&pinned), (vec!["two"], vec!["one", "three"]));
        assert_eq!(pin_key(&pinned.pinned[0].target), pin_key(&two), "it opens the same thing");

        set_pinned(&app, &pinned.pinned[0].target, false).unwrap();
        assert_eq!(titles(&read(&app, 10)), (vec![], vec!["one", "two", "three"]));
        assert!(set_pinned(&app, &two, false).is_err(), "not pinned any more");
    }

    #[test]
    fn an_app_without_a_list_cannot_be_pinned_to() {
        assert!(set_pinned(&AppKey::from_aumid("RustyFiles.NoSuchApp"), &JumpTarget::File(std::env::temp_dir()), true).is_err());
    }
}
