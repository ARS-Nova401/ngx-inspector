use std::{collections::BTreeMap, ffi::c_void, path::Path, ptr::null_mut};

const N: usize = 2048;
const UNION_WORDS: usize = 1025;
type Handle = *mut c_void;
type Status = i32;

pub const VSYNC: u32 = 0x00A879CF;
pub const REFRESH: u32 = 0x0064B541;
pub const FPS: u32 = 0x10835002;
pub const POWER: u32 = 0x1057EB71;
pub const FXAA: u32 = 0x1074C972;
pub const AA_MODE: u32 = 0x107EFC5B;
pub const AA_METHOD: u32 = 0x10D773D2;
pub const AF_MODE: u32 = 0x10D2BB16;
pub const AF_LEVEL: u32 = 0x101E61A9;
pub const SR_OVERRIDE: u32 = 0x10E41E01;
pub const SR_PRESET: u32 = 0x10E41DF3;
pub const SR_MODE: u32 = 0x10AFB768;
pub const SR_SCALE: u32 = 0x10E41DF5;
pub const RR_OVERRIDE: u32 = 0x10E41E02;
pub const RR_PRESET: u32 = 0x10E41DF7;
pub const RR_MODE: u32 = 0x10BD9423;
pub const RR_SCALE: u32 = 0x10C7D4A2;
pub const FG_OVERRIDE: u32 = 0x10E41E03;
pub const FG_MODE: u32 = 0x10308298;
pub const MFG: u32 = 0x104D6667;
pub const MOTION: u32 = 0xB0D384C0;
pub const MOTION_APIS: u32 = 0xB0CC0875;
pub const NR_OVERRIDE: u32 = 0x10E41E04;
pub const NR_PRESET: u32 = 0x10E41DF8;
pub const NGX_SETTINGS: &[u32] = &[SR_OVERRIDE, RR_OVERRIDE, FG_OVERRIDE, NR_OVERRIDE];
pub const COMMON: &[u32] = &[
    VSYNC,
    REFRESH,
    FPS,
    POWER,
    FXAA,
    AA_MODE,
    AA_METHOD,
    AF_MODE,
    AF_LEVEL,
    SR_OVERRIDE,
    SR_PRESET,
    SR_MODE,
    SR_SCALE,
    RR_OVERRIDE,
    RR_PRESET,
    RR_MODE,
    RR_SCALE,
    FG_OVERRIDE,
    FG_MODE,
    MFG,
    MOTION,
    MOTION_APIS,
    NR_OVERRIDE,
    NR_PRESET,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Dword(u32),
    Binary(Vec<u8>),
    Ansi(Vec<u8>),
    Wide(String),
    Qword(u64),
}

impl Value {
    pub fn display(&self) -> String {
        match self {
            Self::Dword(value) => format!("{value:#010X}"),
            Self::Qword(value) => format!("{value:#018X}"),
            Self::Binary(value) => format!("{} bytes", value.len()),
            Self::Ansi(value) => String::from_utf8_lossy(value).into(),
            Self::Wide(value) => value.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub value: Value,
    pub name: String,
    pub local: bool,
    pub predefined: bool,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub profile: Option<String>,
    pub applications: u32,
    pub settings: BTreeMap<u32, Entry>,
}

#[repr(C)]
struct Setting {
    version: u32,
    name: [u16; N],
    id: u32,
    kind: u32,
    location: u32,
    current_predefined: u32,
    predefined_valid: u32,
    predefined: [u32; UNION_WORDS],
    current: [u32; UNION_WORDS],
}

#[repr(C)]
struct Profile {
    version: u32,
    name: [u16; N],
    gpu_support: u32,
    predefined: u32,
    applications: u32,
    settings: u32,
}

#[repr(C)]
struct Application {
    version: u32,
    predefined: u32,
    name: [u16; N],
    friendly: [u16; N],
    launcher: [u16; N],
    file_in_folder: [u16; N],
    flags: u32,
    command_line: [u16; N],
}

const _: () = {
    assert!(std::mem::size_of::<Setting>() == 12_320);
    assert!(std::mem::size_of::<Profile>() == 4_116);
    assert!(std::mem::size_of::<Application>() == 20_492);
};

fn sized<T>(version: u32) -> u32 {
    std::mem::size_of::<T>() as u32 | version << 16
}

fn read_wide(value: &[u16]) -> String {
    String::from_utf16_lossy(&value[..value.iter().position(|&n| n == 0).unwrap_or(value.len())])
}

fn wide(value: &str) -> Result<[u16; N], String> {
    let utf16: Vec<_> = value.encode_utf16().collect();
    if utf16.len() >= N || utf16.contains(&0) {
        return Err("Invalid NVAPI name.".into());
    }
    let mut buffer = [0; N];
    buffer[..utf16.len()].copy_from_slice(&utf16);
    Ok(buffer)
}

impl Setting {
    fn new() -> Self {
        // Every field is an integer or integer array.
        let mut item: Self = unsafe { std::mem::zeroed() };
        item.version = sized::<Self>(1);
        item
    }

    fn from_value(id: u32, value: &Value) -> Result<Self, String> {
        let mut item = Self::new();
        item.id = id;
        item.kind = match value {
            Value::Dword(value) => {
                item.current[0] = *value;
                0
            }
            Value::Qword(value) => {
                item.current[0] = *value as u32;
                item.current[1] = (*value >> 32) as u32;
                4
            }
            Value::Binary(value) if value.len() <= 4096 => {
                item.current[0] = value.len() as u32;
                for (word, chunk) in item.current[1..].iter_mut().zip(value.chunks(4)) {
                    let mut padded = [0; 4];
                    padded[..chunk.len()].copy_from_slice(chunk);
                    *word = u32::from_le_bytes(padded);
                }
                1
            }
            Value::Ansi(value) if value.len() < 4096 && !value.contains(&0) => {
                for (word, chunk) in item.current.iter_mut().zip(value.chunks(4)) {
                    let mut padded = [0; 4];
                    padded[..chunk.len()].copy_from_slice(chunk);
                    *word = u32::from_le_bytes(padded);
                }
                2
            }
            Value::Wide(value) => {
                let utf16 = wide(value)?;
                for (word, pair) in item.current.iter_mut().zip(utf16.chunks_exact(2)) {
                    *word = u32::from(pair[0]) | u32::from(pair[1]) << 16;
                }
                3
            }
            _ => return Err(format!("Invalid value for {id:#010X}.")),
        };
        Ok(item)
    }

    fn entry(&self, inherited: bool) -> Option<Entry> {
        let value = match self.kind {
            0 => Value::Dword(self.current[0]),
            1 if self.current[0] <= 4096 => Value::Binary(
                self.current[1..]
                    .iter()
                    .flat_map(|n| n.to_le_bytes())
                    .take(self.current[0] as usize)
                    .collect(),
            ),
            2 => Value::Ansi(
                self.current
                    .iter()
                    .flat_map(|n| n.to_le_bytes())
                    .take_while(|&n| n != 0)
                    .collect(),
            ),
            3 => Value::Wide(read_wide(
                &self
                    .current
                    .iter()
                    .flat_map(|&n| [n as u16, (n >> 16) as u16])
                    .collect::<Vec<_>>(),
            )),
            4 => Value::Qword(u64::from(self.current[0]) | u64::from(self.current[1]) << 32),
            _ => return None,
        };
        Some(Entry {
            value,
            name: read_wide(&self.name),
            local: !inherited && self.location == 0,
            predefined: self.current_predefined != 0,
        })
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, reserved: Handle, flags: u32) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> Handle;
    fn FreeLibrary(module: Handle) -> i32;
}

struct Library(Handle);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

type Query = unsafe extern "C" fn(u32) -> Handle;
type SessionFn = unsafe extern "C" fn(Handle) -> Status;

macro_rules! query {
    ($query:expr, $id:expr, $signature:ty) => {{
        let address = unsafe { $query($id) };
        if address.is_null() {
            return Err(format!("NVAPI entry {:#010x} is unavailable.", $id));
        }
        unsafe { std::mem::transmute::<Handle, $signature>(address) }
    }};
}

fn prefer_entry(query: Query, preferred: u32, fallback: u32) -> u32 {
    if unsafe { query(preferred) }.is_null() {
        fallback
    } else {
        preferred
    }
}

struct Session {
    _library: Library,
    handle: Handle,
    query: Query,
    close: SessionFn,
    unload: unsafe extern "C" fn() -> Status,
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.handle);
            (self.unload)();
        }
    }
}

impl Session {
    fn open() -> Result<Self, String> {
        let handle = unsafe { LoadLibraryExW(wide("nvapi64.dll")?.as_ptr(), null_mut(), 0x800) };
        if handle.is_null() {
            return Err("The NVIDIA NVAPI driver DLL is unavailable.".into());
        }
        let library = Library(handle);
        let address = unsafe { GetProcAddress(library.0, c"nvapi_QueryInterface".as_ptr().cast()) };
        if address.is_null() {
            return Err("The NVIDIA driver does not expose NVAPI.".into());
        }
        let query = unsafe { std::mem::transmute::<Handle, Query>(address) };
        let initialize = query!(query, 0x0150E828u32, unsafe extern "C" fn() -> Status);
        let unload = query!(query, 0xD22BDD7Eu32, unsafe extern "C" fn() -> Status);
        let create = query!(
            query,
            0x0694D52Eu32,
            unsafe extern "C" fn(*mut Handle) -> Status
        );
        let close = query!(query, 0xDAD9CFF8u32, SessionFn);
        let load = query!(query, 0x375DBD6Bu32, SessionFn);
        let mut handle = null_mut();
        check(unsafe { initialize() }, "Initialize NVAPI")?;
        if let Err(error) = check(unsafe { create(&mut handle) }, "Create DRS session") {
            unsafe {
                unload();
            }
            return Err(error);
        }
        let session = Self {
            _library: library,
            handle,
            query,
            close,
            unload,
        };
        check(unsafe { load(handle) }, "Load driver profiles")?;
        Ok(session)
    }

    fn find(&self, exe: &Path) -> Result<Option<Handle>, String> {
        let find = query!(
            (self.query),
            0xEEE566B2u32,
            unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut Application) -> Status
        );
        let mut application: Application = unsafe { std::mem::zeroed() };
        application.version = sized::<Application>(4);
        let mut profile = null_mut();
        let executable = exe.to_str().ok_or("Unsupported executable path.")?;
        let image = exe
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or("Invalid executable.")?;
        let mut status = unsafe {
            find(
                self.handle,
                wide(executable)?.as_ptr(),
                &mut profile,
                &mut application,
            )
        };
        if status == -166 {
            application.version = sized::<Application>(4);
            status = unsafe {
                find(
                    self.handle,
                    wide(image)?.as_ptr(),
                    &mut profile,
                    &mut application,
                )
            };
        }
        if status == -166 {
            return Ok(None);
        }
        check(status, "Find executable profile")?;
        Ok(Some(profile))
    }

    fn profile(&self, handle: Handle) -> Result<Profile, String> {
        let info = query!(
            (self.query),
            0x61CD6FD6u32,
            unsafe extern "C" fn(Handle, Handle, *mut Profile) -> Status
        );
        let mut value: Profile = unsafe { std::mem::zeroed() };
        value.version = sized::<Profile>(1);
        check(
            unsafe { info(self.handle, handle, &mut value) },
            "Read driver profile",
        )?;
        Ok(value)
    }

    fn create(&self, exe: &Path) -> Result<Handle, String> {
        let make_profile = query!(
            (self.query),
            0xCC176068u32,
            unsafe extern "C" fn(Handle, *mut Profile, *mut Handle) -> Status
        );
        let make_application = query!(
            (self.query),
            0x4347A9DEu32,
            unsafe extern "C" fn(Handle, Handle, *mut Application) -> Status
        );
        let image = exe
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or("Invalid executable.")?;
        let mut data: Profile = unsafe { std::mem::zeroed() };
        data.version = sized::<Profile>(1);
        data.name = wide(&format!("ngx-inspector: {image}"))?;
        let mut handle = null_mut();
        check(
            unsafe { make_profile(self.handle, &mut data, &mut handle) },
            "Create driver profile",
        )?;
        let mut application: Application = unsafe { std::mem::zeroed() };
        application.version = sized::<Application>(4);
        application.name = wide(&image.to_lowercase())?;
        application.friendly = wide(image)?;
        check(
            unsafe { make_application(self.handle, handle, &mut application) },
            "Bind executable",
        )?;
        Ok(handle)
    }

    fn read(&self, exe: &Path, ids: &[u32]) -> Result<Snapshot, String> {
        let local = self.find(exe)?;
        let profile = local.map(|handle| self.profile(handle)).transpose()?;
        let handle = if let Some(handle) = local {
            handle
        } else {
            let global = query!(
                (self.query),
                0x617BFF9Fu32,
                unsafe extern "C" fn(Handle, *mut Handle) -> Status
            );
            let mut handle = null_mut();
            check(
                unsafe { global(self.handle, &mut handle) },
                "Read inherited driver settings",
            )?;
            handle
        };
        let get = query!(
            (self.query),
            prefer_entry(self.query, 0xEA99498D, 0x73BF8338),
            unsafe extern "C" fn(Handle, Handle, u32, *mut Setting, *mut u32) -> Status
        );
        let mut settings = BTreeMap::new();
        for id in ids {
            let mut item = Setting::new();
            let status = unsafe { get(self.handle, handle, *id, &mut item, &mut 0) };
            if status == -160 {
                continue;
            }
            check(status, &format!("Read setting {id:#010x}"))?;
            if let Some(entry) = item.entry(local.is_none()) {
                settings.insert(*id, entry);
            }
        }
        if let Some(profile) = &profile {
            let enumerate = query!(
                (self.query),
                prefer_entry(self.query, 0xCFD6983E, 0xAE3039DA),
                unsafe extern "C" fn(Handle, Handle, u32, *mut u32, *mut Setting) -> Status
            );
            for index in 0..profile.settings.min(8192) {
                let mut count = 1;
                let mut item = Setting::new();
                let status =
                    unsafe { enumerate(self.handle, handle, index, &mut count, &mut item) };
                if status == -7 || count == 0 {
                    break;
                }
                check(status, "Enumerate profile settings")?;
                if let Some(entry) = item.entry(false) {
                    settings.insert(item.id, entry);
                }
            }
        }
        Ok(Snapshot {
            applications: profile.as_ref().map_or(0, |item| item.applications),
            profile: profile.map(|item| read_wide(&item.name)),
            settings,
        })
    }
}

fn check(status: Status, operation: &str) -> Result<(), String> {
    if status == 0 {
        return Ok(());
    }
    let reason = match status {
        -9 => "incompatible driver structure",
        -15 => "API unavailable",
        -137 => "driver requires additional permissions for this setting",
        -160 => "setting unavailable",
        -164 => "profile name already exists",
        -165 => "executable is already assigned",
        -175 => "access denied",
        _ => "driver call failed",
    };
    Err(format!("{operation}: {reason} (NVAPI {status})"))
}

pub fn read(exe: &Path, ids: &[u32]) -> Result<Snapshot, String> {
    Session::open()?.read(exe, ids)
}

pub fn apply(
    exe: &Path,
    expected: &Snapshot,
    changes: &BTreeMap<u32, Option<Value>>,
) -> Result<Snapshot, String> {
    if !exe.is_file() || changes.is_empty() {
        return Err("No executable or changes to apply.".into());
    }
    let session = Session::open()?;
    let ids: Vec<_> = COMMON
        .iter()
        .copied()
        .chain(changes.keys().copied())
        .collect();
    let current = session.read(exe, &ids)?;
    if current.profile != expected.profile
        || current.applications != expected.applications
        || changes.keys().any(|id| {
            let old = expected
                .settings
                .get(id)
                .map(|v| (&v.value, v.local, v.predefined));
            let new = current
                .settings
                .get(id)
                .map(|v| (&v.value, v.local, v.predefined));
            old != new
        })
    {
        return Err(
            "The driver profile changed. Reload it, then review and apply the edits again.".into(),
        );
    }
    let handle = match session.find(exe)? {
        Some(handle) => handle,
        None if changes.values().all(Option::is_none) => return Ok(current),
        None => session.create(exe)?,
    };
    let set = query!(
        (session.query),
        prefer_entry(session.query, 0x8A2CF5F5, 0x577DD202),
        unsafe extern "C" fn(Handle, Handle, *mut Setting, u32, u32) -> Status
    );
    let restore = query!(
        (session.query),
        prefer_entry(session.query, 0x7DD5B261, 0x53F0381E),
        unsafe extern "C" fn(Handle, Handle, u32) -> Status
    );
    for (id, value) in changes {
        let status = if let Some(value) = value {
            let mut item = Setting::from_value(*id, value)?;
            unsafe { set(session.handle, handle, &mut item, 0, 0) }
        } else {
            unsafe { restore(session.handle, handle, *id) }
        };
        if status == -160 && value.is_none() {
            continue;
        }
        check(status, &format!("Change driver setting {id:#010X}"))?;
    }
    let save = query!((session.query), 0xFCBC7E14u32, SessionFn);
    check(unsafe { save(session.handle) }, "Save driver settings")?;
    drop(session);
    read(exe, &ids)
        .map_err(|error| format!("Driver saved, but readback failed: {error}. Reload the profile."))
}
