//! Loading a VST3 module and reading its factory.

use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use vst3::Steinberg::{
    IPluginFactory, IPluginFactory2, IPluginFactory2Trait, IPluginFactoryTrait, PClassInfo,
    PClassInfo2, PFactoryInfo, kResultOk,
};
use vst3::{ComPtr, Interface};

use super::strings::{cid_hex, from_c};

type GetFactory = unsafe extern "system" fn() -> *mut IPluginFactory;
#[cfg(target_os = "macos")]
type BundleEntry = unsafe extern "C" fn(*mut c_void) -> bool;
#[cfg(target_os = "macos")]
type BundleExit = unsafe extern "C" fn() -> bool;
#[cfg(all(unix, not(target_os = "macos")))]
type ModuleEntry = unsafe extern "C" fn(*mut c_void) -> bool;
#[cfg(all(unix, not(target_os = "macos")))]
type ModuleExit = unsafe extern "C" fn() -> bool;
#[cfg(windows)]
type InitDll = unsafe extern "system" fn() -> bool;
#[cfg(windows)]
type ExitDll = unsafe extern "system" fn() -> bool;

#[cfg(target_os = "macos")]
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(
        allocator: *const c_void,
        buffer: *const u8,
        length: isize,
        is_directory: u8,
    ) -> *const c_void;
    fn CFBundleCreate(allocator: *const c_void, url: *const c_void) -> *mut c_void;
    fn CFRelease(object: *const c_void);
}

/// What a factory says about one class.
pub(crate) struct ClassInfo {
    pub(crate) cid: [c_char; 16],
    pub(crate) category: String,
    pub(crate) name: String,
    pub(crate) sub_categories: String,
    pub(crate) vendor: String,
    pub(crate) version: String,
}

impl ClassInfo {
    /// The class id in hex.
    pub(crate) fn cid_hex(&self) -> String {
        cid_hex(&self.cid)
    }
}

/// A loaded module. Its exit function runs when the last user drops it.
pub(crate) struct Module {
    factory: Option<ComPtr<IPluginFactory>>,
    #[cfg(target_os = "macos")]
    bundle: *mut c_void,
    library: Option<libloading::Library>,
}

// SAFETY: the factory and module functions are thread-safe by the VST3
// spec; the bundle reference is only released in `Drop`.
unsafe impl Send for Module {}
// SAFETY: see `Send`.
unsafe impl Sync for Module {}

static LOADED: Mutex<Vec<(PathBuf, Weak<Module>)>> = Mutex::new(Vec::new());

fn binary_path(bundle: &Path) -> PathBuf {
    if bundle.is_file() {
        return bundle.to_path_buf();
    }
    let stem = bundle.file_stem().unwrap_or_default();
    #[cfg(target_os = "macos")]
    let dir = bundle.join("Contents/MacOS");
    #[cfg(all(unix, not(target_os = "macos")))]
    let dir = bundle.join(format!("Contents/{}-linux", std::env::consts::ARCH));
    #[cfg(windows)]
    let dir = bundle.join("Contents/x86_64-win");
    #[cfg(all(unix, not(target_os = "macos")))]
    let named = dir.join(format!("{}.so", stem.to_string_lossy()));
    #[cfg(windows)]
    let named = dir.join(format!("{}.vst3", stem.to_string_lossy()));
    #[cfg(target_os = "macos")]
    let named = dir.join(stem);
    if named.exists() {
        return named;
    }
    std::fs::read_dir(&dir)
        .ok()
        .and_then(|entries| entries.flatten().map(|e| e.path()).find(|p| p.is_file()))
        .unwrap_or(named)
}

impl Module {
    /// Loads the bundle or file at `path`, or reuses it when already loaded.
    pub(crate) fn load(path: &Path) -> Result<Arc<Self>, String> {
        let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
        loaded.retain(|(_, module)| module.strong_count() > 0);
        if let Some(module) = loaded
            .iter()
            .find(|(loaded_path, _)| loaded_path == path)
            .and_then(|(_, module)| module.upgrade())
        {
            return Ok(module);
        }
        let module = Arc::new(Self::open(path)?);
        loaded.push((path.to_path_buf(), Arc::downgrade(&module)));
        Ok(module)
    }

    fn open(path: &Path) -> Result<Self, String> {
        let binary = binary_path(path);
        // SAFETY: loading a plugin runs its initializers. That is the point
        // of a plugin host; scans run in a separate process.
        let library =
            unsafe { libloading::Library::new(&binary) }.map_err(|error| error.to_string())?;
        #[cfg(target_os = "macos")]
        let bundle = {
            use std::os::unix::ffi::OsStrExt;
            let bytes = path.as_os_str().as_bytes();
            // SAFETY: plain CoreFoundation calls; the URL is released.
            let bundle = unsafe {
                let url = CFURLCreateFromFileSystemRepresentation(
                    std::ptr::null(),
                    bytes.as_ptr(),
                    isize::try_from(bytes.len()).unwrap_or(0),
                    1,
                );
                if url.is_null() {
                    return Err("bad bundle path".into());
                }
                let bundle = CFBundleCreate(std::ptr::null(), url);
                CFRelease(url);
                bundle
            };
            // SAFETY: `bundleEntry` takes the module's CFBundleRef.
            unsafe {
                if let Ok(entry) = library.get::<BundleEntry>(b"bundleEntry\0")
                    && !entry(bundle)
                {
                    return Err("bundleEntry failed".into());
                }
            }
            bundle
        };
        #[cfg(all(unix, not(target_os = "macos")))]
        // SAFETY: `ModuleEntry` accepts a null library handle.
        unsafe {
            if let Ok(entry) = library.get::<ModuleEntry>(b"ModuleEntry\0")
                && !entry(std::ptr::null_mut())
            {
                return Err("ModuleEntry failed".into());
            }
        }
        #[cfg(windows)]
        // SAFETY: `InitDll` takes no arguments.
        unsafe {
            if let Ok(entry) = library.get::<InitDll>(b"InitDll\0")
                && !entry()
            {
                return Err("InitDll failed".into());
            }
        }
        // SAFETY: `GetPluginFactory` returns an owned factory reference.
        let factory = unsafe {
            let get = library
                .get::<GetFactory>(b"GetPluginFactory\0")
                .map_err(|error| error.to_string())?;
            ComPtr::from_raw(get())
        };
        let module = Self {
            factory,
            #[cfg(target_os = "macos")]
            bundle,
            library: Some(library),
        };
        if module.factory.is_none() {
            return Err("the module has no plugin factory".into());
        }
        Ok(module)
    }

    /// Every class in the factory.
    pub(crate) fn classes(&self) -> Vec<ClassInfo> {
        let Some(factory) = &self.factory else {
            return Vec::new();
        };
        let factory2 = factory.cast::<IPluginFactory2>();
        // SAFETY: plain factory queries with writable info structs.
        unsafe {
            let mut info: PFactoryInfo = std::mem::zeroed();
            let vendor = if factory.getFactoryInfo(&mut info) == kResultOk {
                from_c(&info.vendor)
            } else {
                String::new()
            };
            (0..factory.countClasses())
                .filter_map(|index| {
                    if let Some(factory2) = &factory2 {
                        let mut info: PClassInfo2 = std::mem::zeroed();
                        if factory2.getClassInfo2(index, &mut info) == kResultOk {
                            let class_vendor = from_c(&info.vendor);
                            return Some(ClassInfo {
                                cid: info.cid,
                                category: from_c(&info.category),
                                name: from_c(&info.name),
                                sub_categories: from_c(&info.subCategories),
                                vendor: if class_vendor.is_empty() {
                                    vendor.clone()
                                } else {
                                    class_vendor
                                },
                                version: from_c(&info.version),
                            });
                        }
                    }
                    let mut info: PClassInfo = std::mem::zeroed();
                    (factory.getClassInfo(index, &mut info) == kResultOk).then(|| ClassInfo {
                        cid: info.cid,
                        category: from_c(&info.category),
                        name: from_c(&info.name),
                        sub_categories: String::new(),
                        vendor: vendor.clone(),
                        version: String::new(),
                    })
                })
                .collect()
        }
    }

    /// Creates an instance of class `cid` through interface `I`.
    pub(crate) fn create<I: Interface>(&self, cid: &[c_char; 16]) -> Option<ComPtr<I>> {
        let factory = self.factory.as_ref()?;
        let mut object: *mut c_void = std::ptr::null_mut();
        let iid = I::IID;
        // SAFETY: `cid` and `iid` are 16-byte ids; on success `object` is an
        // owned reference to `I`.
        unsafe {
            let result = factory.createInstance(cid.as_ptr(), iid.as_ptr().cast(), &mut object);
            if result != kResultOk {
                return None;
            }
            ComPtr::from_raw(object.cast::<I>())
        }
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        self.factory = None;
        let Some(library) = self.library.take() else {
            return;
        };
        // SAFETY: every object from this module has been released, since
        // each holds an `Arc<Module>`.
        unsafe {
            #[cfg(target_os = "macos")]
            {
                if let Ok(exit) = library.get::<BundleExit>(b"bundleExit\0") {
                    exit();
                }
                if !self.bundle.is_null() {
                    CFRelease(self.bundle);
                }
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            if let Ok(exit) = library.get::<ModuleExit>(b"ModuleExit\0") {
                exit();
            }
            #[cfg(windows)]
            if let Ok(exit) = library.get::<ExitDll>(b"ExitDll\0") {
                exit();
            }
        }
        drop(library);
    }
}
