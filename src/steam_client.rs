//! Loading Steam's native client library. The library stays loaded for the lifetime of its IPC objects.
use anyhow::{Context, Result};
use libloading::Library;
use std::ffi::c_char;
use std::path::{Path, PathBuf};

pub fn library_path(steam: &Path) -> Result<PathBuf> {
    #[cfg(windows)]
    let candidates = vec![steam.join("steamclient64.dll")];
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    let candidates = vec![steam.join("linuxarm64/steamclient.so")];
    #[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
    let candidates = vec![steam.join("linux64/steamclient.so")];
    #[cfg(target_os = "macos")]
    let candidates = vec![
        steam.join("Steam.AppBundle/Steam/Contents/MacOS/steamclient.dylib"),
        steam.join("Steam.app/Contents/MacOS/steamclient.dylib"),
        steam.join("steamclient.dylib"),
    ];
    candidates.into_iter().find(|p| p.is_file())
        .context("Steam's native client library is missing. Start the desktop Steam client to finish installing it.")
}

pub fn load(path: &Path) -> Result<Library> {
    #[cfg(windows)]
    let library = unsafe {
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        libloading::os::windows::Library::load_with_flags(
            path,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?
        .into()
    };
    #[cfg(unix)]
    let library = unsafe { Library::new(path) }.with_context(|| {
        format!(
            "Could not load {}. The helper must match the Steam library's CPU architecture.",
            path.display()
        )
    })?;
    Ok(library)
}

/// Owns a pipe and its user. Release IPC objects before unloading their code, including on errors.
pub struct Connection {
    pub library: Library,
    #[cfg(unix)]
    pub path: PathBuf,
    pub client: *mut std::ffi::c_void,
    pub pipe: i32,
    pub user: i32,
}

impl Connection {
    pub fn open(version: &std::ffi::CStr) -> Result<Self> {
        use crate::steam::vfn;
        use std::ffi::c_void;
        let steam = crate::steam::SteamInstallation::detect()?;
        let path = library_path(&steam.steam_path)?;
        let library = load(&path)?;
        unsafe {
            let create = library
                .get::<unsafe extern "C" fn(*const c_char, *mut i32) -> *mut c_void>(
                    b"CreateInterface\0",
                )?;
            let client = create(version.as_ptr(), std::ptr::null_mut());
            anyhow::ensure!(!client.is_null(), "{version:?} unavailable");
            let mut connection = Self {
                library,
                #[cfg(unix)]
                path,
                client,
                pipe: 0,
                user: 0,
            };
            let create_pipe: unsafe extern "C" fn(*mut c_void) -> i32 =
                std::mem::transmute(vfn(client, 0));
            connection.pipe = create_pipe(client);
            anyhow::ensure!(connection.pipe != 0, "Steam is not running");
            let connect: unsafe extern "C" fn(*mut c_void, i32) -> i32 =
                std::mem::transmute(vfn(client, 2));
            connection.user = connect(client, connection.pipe);
            anyhow::ensure!(connection.user != 0, "Sign in to Steam and try again");
            Ok(connection)
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        use crate::steam::vfn;
        use std::ffi::c_void;
        unsafe {
            if self.user != 0 {
                let release: unsafe extern "C" fn(*mut c_void, i32, i32) =
                    std::mem::transmute(vfn(self.client, 4));
                release(self.client, self.pipe, self.user);
            }
            if self.pipe != 0 {
                let release: unsafe extern "C" fn(*mut c_void, i32) -> bool =
                    std::mem::transmute(vfn(self.client, 1));
                release(self.client, self.pipe);
            }
        }
    }
}

/// Snapshot only readable segments of the loaded ELF/Mach-O image. Holes are zero-filled;
/// constructing one raw slice across the whole image would touch unmapped/PROT_NONE pages.
#[cfg(unix)]
pub unsafe fn module_image(
    path: &Path,
    symbol: *const std::ffi::c_void,
) -> Result<(usize, Vec<u8>)> {
    use object::{Object, ObjectSegment};
    let data = std::fs::read(path)?;
    let data = native_slice(&data)?;
    let file = object::File::parse(data)?;
    let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
    anyhow::ensure!(
        unsafe { libc::dladdr(symbol, &mut info) } != 0,
        "Cannot locate loaded Steam client"
    );
    let base = info.dli_fbase as usize;
    let preferred = file
        .segments()
        .filter(|s| s.file_range().0 == 0 && s.file_range().1 > 0)
        .map(|s| s.address())
        .min()
        .context("No image header segment")?;
    let readable = |s: &object::Segment<'_, '_>| match s.flags() {
        object::SegmentFlags::Elf { p_flags } => p_flags & object::elf::PF_R != 0,
        object::SegmentFlags::MachO { initprot, .. } => initprot & object::macho::VM_PROT_READ != 0,
        _ => false,
    };
    let end = file
        .segments()
        .filter(&readable)
        .filter_map(|s| s.address().checked_add(s.size()))
        .max()
        .context("No readable segments")?;
    let size = end.checked_sub(preferred).context("Invalid image size")? as usize;
    anyhow::ensure!(
        size > 0 && size <= 512 * 1024 * 1024,
        "Invalid Steam image size"
    );
    let mut image = vec![0; size];
    for segment in file.segments().filter(readable) {
        let offset = segment
            .address()
            .checked_sub(preferred)
            .context("Invalid segment address")? as usize;
        let len = segment.size() as usize;
        let dest = image
            .get_mut(offset..offset.checked_add(len).context("Segment overflow")?)
            .context("Segment outside image")?;
        // The loader has mapped these readable segments. Keep `Library` alive while copying.
        dest.copy_from_slice(unsafe {
            std::slice::from_raw_parts((base + offset) as *const u8, len)
        });
    }
    Ok((base, image))
}

#[cfg(unix)]
fn native_slice(data: &[u8]) -> Result<&[u8]> {
    use object::read::macho::FatArch;
    let cpu = if cfg!(target_arch = "aarch64") {
        object::macho::CPU_TYPE_ARM64
    } else {
        object::macho::CPU_TYPE_X86_64
    };
    match object::FileKind::parse(data)? {
        object::FileKind::MachOFat32 => object::read::macho::MachOFatFile32::parse(data)?
            .arches()
            .iter()
            .find(|a| a.cputype() == cpu)
            .context("No matching Steam architecture")?
            .data(data)
            .map_err(Into::into),
        object::FileKind::MachOFat64 => object::read::macho::MachOFatFile64::parse(data)?
            .arches()
            .iter()
            .find(|a| a.cputype() == cpu)
            .context("No matching Steam architecture")?
            .data(data)
            .map_err(Into::into),
        _ => Ok(data),
    }
}

#[cfg(unix)]
mod status {
    use super::*;
    use crate::steam::vfn;
    use std::ffi::c_void;
    type Ptr = *mut c_void;

    struct Status {
        _connection: Connection,
        user_api: Ptr,
        friends: Ptr,
    }
    impl Status {
        fn open() -> Result<Self> {
            let connection = Connection::open(c"SteamClient019")?;
            unsafe {
                let get_user: unsafe extern "C" fn(Ptr, i32, i32, *const c_char) -> Ptr =
                    std::mem::transmute(vfn(connection.client, 5));
                let get_friends: unsafe extern "C" fn(Ptr, i32, i32, *const c_char) -> Ptr =
                    std::mem::transmute(vfn(connection.client, 8));
                let user_api = get_user(
                    connection.client,
                    connection.user,
                    connection.pipe,
                    c"SteamUser019".as_ptr(),
                );
                let friends = get_friends(
                    connection.client,
                    connection.user,
                    connection.pipe,
                    c"SteamFriends015".as_ptr(),
                );
                anyhow::ensure!(
                    !user_api.is_null() && !friends.is_null(),
                    "Steam status interfaces unavailable"
                );
                Ok(Self {
                    _connection: connection,
                    user_api,
                    friends,
                })
            }
        }
        fn read(&self) -> (u32, u32) {
            unsafe {
                let logged_on: unsafe extern "C" fn(Ptr) -> bool =
                    std::mem::transmute(vfn(self.user_api, 1));
                if !logged_on(self.user_api) {
                    return (0, 0);
                }
                let steam_id: unsafe extern "C" fn(Ptr) -> u64 =
                    std::mem::transmute(vfn(self.user_api, 2));
                let id = steam_id(self.user_api);
                // FriendGameInfo_t begins with CGameID. Over-allocate and align for either Unix ABI.
                let mut info = [0u64; 8];
                let game: unsafe extern "C" fn(Ptr, u64, *mut u64) -> bool =
                    std::mem::transmute(vfn(self.friends, 8));
                let appid =
                    if game(self.friends, id, info.as_mut_ptr()) && info[0] <= u32::MAX as u64 {
                        info[0] as u32
                    } else {
                        0
                    };
                (id as u32, appid)
            }
        }
    }
    thread_local! { static CONNECTION: std::cell::RefCell<Option<Status>> = const { std::cell::RefCell::new(None) }; }
    pub fn read() -> (u32, u32) {
        CONNECTION.with(|cell| {
            let mut connection = cell.borrow_mut();
            if connection.is_none() {
                *connection = Status::open().ok();
            }
            let result = connection.as_ref().map(Status::read).unwrap_or_default();
            if result.0 == 0 {
                *connection = None;
            }
            result
        })
    }
}
#[cfg(unix)]
pub use status::read as status;

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn snapshots_loaded_image_without_reading_segment_holes() {
        extern "C" fn anchor() -> u32 {
            0x12345678
        }
        let symbol = anchor as *const std::ffi::c_void;
        let (base, image) =
            unsafe { module_image(&std::env::current_exe().unwrap(), symbol) }.unwrap();
        let offset = symbol as usize - base;
        let loaded = unsafe { std::slice::from_raw_parts(symbol.cast::<u8>(), 8) };
        assert_eq!(&image[offset..offset + 8], loaded);
    }
}
