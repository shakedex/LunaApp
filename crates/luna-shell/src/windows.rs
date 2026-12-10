//! Windows: a `DropTarget` verb on folders and drives, served by Luna's COM
//! class. Everything lives under `HKCU\Software\Classes`, so it is per user
//! and needs no admin rights.
//!
//! An unsigned app's verbs show under "Show more options" on Windows 11: the
//! short menu takes only signed, packaged apps.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, POINTL, WIN32_ERROR};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoInitializeEx, CoRegisterClassObject,
    CoRevokeClassObject, CoUninitialize, DVASPECT_CONTENT, FORMATETC, IClassFactory,
    IClassFactory_Impl, IDataObject, REGCLS_AGILE, REGCLS_MULTIPLEUSE, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, IDropTarget, IDropTarget_Impl, ReleaseStgMedium,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::{BOOL, GUID, IUnknown, Interface, PCWSTR, Ref, implement};

/// Luna's COM class: what the verb's `DropTarget` names.
const CLSID: GUID = GUID::from_u128(0x35C8668D_2409_48EC_91EB_ED3E1D798927);

/// The class as the registry writes it: `{35C8668D-…}`.
fn clsid_text() -> String {
    format!("{{{CLSID:?}}}")
}

/// Where the class is registered, for this user.
fn clsid_key() -> String {
    format!(r"Software\Classes\CLSID\{}", clsid_text())
}
/// The verb's key name, under each of `VERB_PARENTS`.
const VERB: &str = "Luna.CreateReport";
/// Folders, and drives (a mounted card is a drive).
const VERB_PARENTS: [&str; 2] = [
    r"Software\Classes\Directory\shell",
    r"Software\Classes\Drive\shell",
];

pub(crate) type OnFolders = Box<dyn Fn(Vec<PathBuf>) + Send + Sync>;

pub(crate) fn installed() -> bool {
    let key = format!(r"{}\{VERB}\DropTarget", VERB_PARENTS[0]);
    read_string(&key, "CLSID").is_some()
}

pub(crate) fn install() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let exe = exe.to_string_lossy();
    let class = clsid_key();
    set(&class, "", "Luna")?;
    set(
        &format!(r"{class}\LocalServer32"),
        "",
        &format!("\"{exe}\""),
    )?;
    for parent in VERB_PARENTS {
        let verb = format!(r"{parent}\{VERB}");
        set(&verb, "MUIVerb", crate::LABEL)?;
        set(&verb, "Icon", &format!("\"{exe}\",0"))?;
        // Any number of selected items, all in one invocation.
        set(&verb, "MultiSelectModel", "Player")?;
        set(&format!(r"{verb}\DropTarget"), "CLSID", &clsid_text())?;
    }
    Ok(())
}

pub(crate) fn remove() -> io::Result<()> {
    for parent in VERB_PARENTS {
        delete_tree(&format!(r"{parent}\{VERB}"))?;
    }
    delete_tree(&clsid_key())
}

/// Luna's class registration with COM, revoked on drop.
pub(crate) struct Registration {
    stop: mpsc::Sender<()>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Registers Luna's class on a thread of its own in the multithreaded
/// apartment; Explorer's calls arrive on COM's threads, never the UI's.
pub(crate) fn listen(on_folders: OnFolders) -> Option<Registration> {
    let (stop, stopped) = mpsc::channel::<()>();
    let (ready, is_ready) = mpsc::channel::<bool>();
    let thread = std::thread::Builder::new()
        .name("luna-shell".into())
        .spawn(move || {
            // SAFETY: plain COM set-up on this thread, undone below.
            let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if init.is_err() {
                tracing::error!("right-click menu: COM didn't start: {init:?}");
                let _ = ready.send(false);
                return;
            }
            let factory: IClassFactory = Factory(std::sync::Arc::new(on_folders)).into();
            // SAFETY: registers a live class object; revoked before this thread ends.
            let cookie = unsafe {
                CoRegisterClassObject(
                    &CLSID,
                    &factory,
                    CLSCTX_LOCAL_SERVER,
                    REGCLS_MULTIPLEUSE | REGCLS_AGILE,
                )
            };
            match cookie {
                Ok(cookie) => {
                    let _ = ready.send(true);
                    let _ = stopped.recv();
                    // SAFETY: the cookie CoRegisterClassObject returned.
                    let _ = unsafe { CoRevokeClassObject(cookie) };
                }
                Err(e) => {
                    tracing::error!("right-click menu: couldn't register with COM: {e}");
                    let _ = ready.send(false);
                }
            }
            drop(factory);
            // SAFETY: matches the CoInitializeEx above.
            unsafe { CoUninitialize() };
        })
        .ok()?;
    if is_ready.recv().unwrap_or(false) {
        Some(Registration {
            stop,
            thread: Some(thread),
        })
    } else {
        let _ = thread.join();
        None
    }
}

type Shared = std::sync::Arc<OnFolders>;

#[implement(IClassFactory)]
struct Factory(Shared);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> windows::core::Result<()> {
        if !outer.is_null() {
            return Err(windows::Win32::Foundation::CLASS_E_NOAGGREGATION.into());
        }
        let target: IDropTarget = Target(self.0.clone()).into();
        // SAFETY: `iid` and `object` come from COM's CreateInstance call.
        unsafe { target.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

/// What Explorer "drops" the selection on.
#[implement(IDropTarget)]
struct Target(Shared);

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        _data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        set_effect(effect);
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        set_effect(effect);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        set_effect(effect);
        let data = data.ok()?;
        let folders = paths(data)?;
        if !folders.is_empty() {
            (self.0)(folders);
        }
        Ok(())
    }
}

fn set_effect(effect: *mut DROPEFFECT) {
    if !effect.is_null() {
        // SAFETY: COM passes a valid out-pointer when it isn't null.
        unsafe { *effect = DROPEFFECT_COPY };
    }
}

/// The paths in a data object's `CF_HDROP`.
fn paths(data: &IDataObject) -> windows::core::Result<Vec<PathBuf>> {
    let format = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    // SAFETY: GetData fills a medium we release below.
    let mut medium = unsafe { data.GetData(&format)? };
    // SAFETY: a CF_HDROP medium in an HGLOBAL is an HDROP.
    let drop = HDROP(unsafe { medium.u.hGlobal.0 });
    let mut out = Vec::new();
    // SAFETY: DragQueryFileW over the HDROP; 0xFFFFFFFF asks for the count.
    let count = unsafe { DragQueryFileW(drop, u32::MAX, None) };
    for i in 0..count {
        // SAFETY: as above; the length excludes the terminating NUL.
        let len = unsafe { DragQueryFileW(drop, i, None) } as usize;
        let mut buf = vec![0u16; len + 1];
        // SAFETY: `buf` holds len + 1 code units.
        let got = unsafe { DragQueryFileW(drop, i, Some(&mut buf)) } as usize;
        out.push(PathBuf::from(String::from_utf16_lossy(&buf[..got])));
    }
    // SAFETY: the medium GetData returned.
    unsafe { ReleaseStgMedium(&mut medium) };
    Ok(out)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check(err: WIN32_ERROR) -> io::Result<()> {
    if err.is_ok() {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(err.0 as i32))
    }
}

fn set(key: &str, name: &str, value: &str) -> io::Result<()> {
    let (key, name, data) = (wide(key), wide(name), wide(value));
    // SAFETY: NUL-terminated wide strings; the data length is in bytes.
    check(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            // An empty name is the key's default value.
            if name.len() == 1 {
                PCWSTR::null()
            } else {
                PCWSTR(name.as_ptr())
            },
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
    })
}

fn read_string(key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut buf = vec![0u16; 1024];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: `buf` holds `bytes` bytes.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    err.is_ok().then(|| {
        let units = (bytes as usize / 2).saturating_sub(1);
        String::from_utf16_lossy(&buf[..units])
    })
}

fn delete_tree(key: &str) -> io::Result<()> {
    let key = wide(key);
    // SAFETY: a NUL-terminated wide string.
    let err = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())) };
    if err == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_class_is_written_as_the_registry_expects() {
        assert_eq!(clsid_text(), "{35C8668D-2409-48EC-91EB-ED3E1D798927}");
        assert_eq!(
            clsid_key(),
            r"Software\Classes\CLSID\{35C8668D-2409-48EC-91EB-ED3E1D798927}"
        );
    }
}
