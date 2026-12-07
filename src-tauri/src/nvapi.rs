use crate::nip_manager::{lookup_drs_setting_name, NipProfile, NipProfileSetting};

pub const NVAPI_UNICODE_STRING_MAX: usize = 2048;

pub const NVDRS_DWORD_TYPE: i32 = 0;
pub const NVDRS_BINARY_TYPE: i32 = 1;
pub const NVDRS_STRING_TYPE: i32 = 2;
pub const NVDRS_WSTRING_TYPE: i32 = 3;
pub const NVDRS_QWORD_TYPE: i32 = 4;

pub const NVDRS_CURRENT_PROFILE_LOCATION: i32 = 0;

pub const fn make_nvapi_version<T>(ver: u32) -> u32 {
    (std::mem::size_of::<T>() as u32) | (ver << 16)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NvDrsSettingUnion {
    pub raw: [u8; 4100],
}

impl Default for NvDrsSettingUnion {
    fn default() -> Self {
        Self { raw: [0u8; 4100] }
    }
}

impl NvDrsSettingUnion {
    pub fn as_dword(&self) -> u32 {
        u32::from_le_bytes([self.raw[0], self.raw[1], self.raw[2], self.raw[3]])
    }

    pub fn set_dword(&mut self, value: u32) {
        self.raw.fill(0);
        self.raw[0..4].copy_from_slice(&value.to_le_bytes());
    }

    pub fn as_qword(&self) -> u64 {
        u64::from_le_bytes([
            self.raw[0],
            self.raw[1],
            self.raw[2],
            self.raw[3],
            self.raw[4],
            self.raw[5],
            self.raw[6],
            self.raw[7],
        ])
    }

    pub fn set_qword(&mut self, value: u64) {
        self.raw.fill(0);
        self.raw[0..8].copy_from_slice(&value.to_le_bytes());
    }

    pub fn as_wstring(&self) -> String {
        let mut units = [0u16; NVAPI_UNICODE_STRING_MAX];
        for (i, chunk) in self.raw[0..4096].chunks_exact(2).enumerate() {
            units[i] = u16::from_le_bytes([chunk[0], chunk[1]]);
        }
        decode_wide_fixed(&units)
    }

    pub fn set_wstring(&mut self, value: &str) {
        self.raw.fill(0);
        let mut idx = 0usize;
        for unit in value.encode_utf16().take(NVAPI_UNICODE_STRING_MAX - 1) {
            let bytes = unit.to_le_bytes();
            self.raw[idx * 2] = bytes[0];
            self.raw[idx * 2 + 1] = bytes[1];
            idx += 1;
        }
    }

    pub fn as_ansi_string(&self) -> String {
        let end = self.raw[0..4096]
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(4096);
        String::from_utf8_lossy(&self.raw[0..end]).into_owned()
    }

    pub fn set_ansi_string(&mut self, value: &str) {
        self.raw.fill(0);
        let bytes = value.as_bytes();
        let copy_len = bytes.len().min(4095);
        self.raw[0..copy_len].copy_from_slice(&bytes[0..copy_len]);
    }

    pub fn as_binary_hex(&self) -> String {
        let len = (self.as_dword() as usize).min(4096);
        let mut out = String::with_capacity(len * 2);
        for b in &self.raw[4..4 + len] {
            use std::fmt::Write as _;
            let _ = write!(&mut out, "{b:02X}");
        }
        out
    }

    pub fn set_binary_hex(&mut self, hex_str: &str) -> bool {
        self.raw.fill(0);
        let clean: String = hex_str
            .trim()
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-' && *c != ':')
            .collect();
        let stripped = clean
            .strip_prefix("0x")
            .or_else(|| clean.strip_prefix("0X"))
            .unwrap_or(&clean);
        if stripped.len() % 2 != 0 {
            return false;
        }
        let max_bytes = (stripped.len() / 2).min(4096);
        let mut parsed = Vec::with_capacity(max_bytes);
        for pair in stripped.as_bytes().chunks_exact(2).take(max_bytes) {
            let Ok(s) = std::str::from_utf8(pair) else {
                return false;
            };
            let Ok(b) = u8::from_str_radix(s, 16) else {
                return false;
            };
            parsed.push(b);
        }
        self.raw[0..4].copy_from_slice(&(parsed.len() as u32).to_le_bytes());
        self.raw[4..4 + parsed.len()].copy_from_slice(&parsed);
        true
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NvDrsSetting {
    pub version: u32,
    pub setting_name: [u16; NVAPI_UNICODE_STRING_MAX],
    pub setting_id: u32,
    pub setting_type: i32,
    pub setting_location: i32,
    pub is_current_predefined: u32,
    pub is_predefined_valid: u32,
    pub predefined_value: NvDrsSettingUnion,
    pub current_value: NvDrsSettingUnion,
}

impl Default for NvDrsSetting {
    fn default() -> Self {
        Self::new()
    }
}

impl NvDrsSetting {
    pub fn new() -> Self {
        Self {
            version: NVDRS_SETTING_VER,
            setting_name: [0u16; NVAPI_UNICODE_STRING_MAX],
            setting_id: 0,
            setting_type: NVDRS_DWORD_TYPE,
            setting_location: NVDRS_CURRENT_PROFILE_LOCATION,
            is_current_predefined: 0,
            is_predefined_valid: 0,
            predefined_value: NvDrsSettingUnion::default(),
            current_value: NvDrsSettingUnion::default(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NvDrsProfile {
    pub version: u32,
    pub profile_name: [u16; NVAPI_UNICODE_STRING_MAX],
    pub gpu_support: u32,
    pub is_predefined: u32,
    pub num_of_apps: u32,
    pub num_of_settings: u32,
}

impl Default for NvDrsProfile {
    fn default() -> Self {
        Self::new()
    }
}

impl NvDrsProfile {
    pub fn new() -> Self {
        Self {
            version: NVDRS_PROFILE_VER,
            profile_name: [0u16; NVAPI_UNICODE_STRING_MAX],
            gpu_support: 0,
            is_predefined: 0,
            num_of_apps: 0,
            num_of_settings: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NvDrsApplicationV4 {
    pub version: u32,
    pub is_predefined: u32,
    pub app_name: [u16; NVAPI_UNICODE_STRING_MAX],
    pub user_friendly_name: [u16; NVAPI_UNICODE_STRING_MAX],
    pub launcher: [u16; NVAPI_UNICODE_STRING_MAX],
    pub file_in_folder: [u16; NVAPI_UNICODE_STRING_MAX],
    pub bitvector1: u32,
    pub command_line: [u16; NVAPI_UNICODE_STRING_MAX],
}

impl NvDrsApplicationV4 {
    pub fn new() -> Self {
        Self {
            version: NVDRS_APPLICATION_VER_V4,
            is_predefined: 0,
            app_name: [0u16; NVAPI_UNICODE_STRING_MAX],
            user_friendly_name: [0u16; NVAPI_UNICODE_STRING_MAX],
            launcher: [0u16; NVAPI_UNICODE_STRING_MAX],
            file_in_folder: [0u16; NVAPI_UNICODE_STRING_MAX],
            bitvector1: 0,
            command_line: [0u16; NVAPI_UNICODE_STRING_MAX],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NvDrsApplicationV1 {
    pub version: u32,
    pub is_predefined: u32,
    pub app_name: [u16; NVAPI_UNICODE_STRING_MAX],
    pub user_friendly_name: [u16; NVAPI_UNICODE_STRING_MAX],
    pub launcher: [u16; NVAPI_UNICODE_STRING_MAX],
}

impl NvDrsApplicationV1 {
    pub fn new() -> Self {
        Self {
            version: NVDRS_APPLICATION_VER_V1,
            is_predefined: 0,
            app_name: [0u16; NVAPI_UNICODE_STRING_MAX],
            user_friendly_name: [0u16; NVAPI_UNICODE_STRING_MAX],
            launcher: [0u16; NVAPI_UNICODE_STRING_MAX],
        }
    }
}

pub const NVDRS_SETTING_VER: u32 = make_nvapi_version::<NvDrsSetting>(1);
pub const NVDRS_PROFILE_VER: u32 = make_nvapi_version::<NvDrsProfile>(1);
pub const NVDRS_APPLICATION_VER_V4: u32 = make_nvapi_version::<NvDrsApplicationV4>(4);
pub const NVDRS_APPLICATION_VER_V1: u32 = make_nvapi_version::<NvDrsApplicationV1>(1);

pub fn encode_wide_fixed<const N: usize>(value: &str) -> [u16; N] {
    let mut out = [0u16; N];
    for (idx, unit) in value.encode_utf16().take(N.saturating_sub(1)).enumerate() {
        out[idx] = unit;
    }
    out
}

pub fn decode_wide_fixed(units: &[u16]) -> String {
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

#[derive(Debug, Clone)]
pub enum NvapiError {
    Unavailable(String),
    RequiresAdmin,
    Failed(String),
}

impl std::fmt::Display for NvapiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(msg) => write!(f, "NVAPI unavailable: {msg}"),
            Self::RequiresAdmin => write!(f, "NVAPI DRS write requires Administrator privileges"),
            Self::Failed(msg) => write!(f, "NVAPI DRS error: {msg}"),
        }
    }
}

pub fn setting_type_from_str(value_type: &str) -> i32 {
    match value_type.trim().to_ascii_lowercase().as_str() {
        "qword" => NVDRS_QWORD_TYPE,
        "string" | "wstring" => NVDRS_WSTRING_TYPE,
        "ansistring" => NVDRS_STRING_TYPE,
        "binary" => NVDRS_BINARY_TYPE,
        _ => NVDRS_DWORD_TYPE,
    }
}

pub fn setting_type_to_str(setting_type: i32) -> &'static str {
    match setting_type {
        NVDRS_QWORD_TYPE => "Qword",
        NVDRS_WSTRING_TYPE => "String",
        NVDRS_STRING_TYPE => "AnsiString",
        NVDRS_BINARY_TYPE => "Binary",
        _ => "Dword",
    }
}

pub fn nvdrs_setting_to_nip(setting: &NvDrsSetting) -> NipProfileSetting {
    let raw_name = decode_wide_fixed(&setting.setting_name);
    let setting_id = setting.setting_id;
    let setting_id_hex = format!("0x{setting_id:08X}");
    let setting_name_info = if !raw_name.trim().is_empty() {
        raw_name.trim().to_string()
    } else if let Some(known) = lookup_drs_setting_name(setting_id) {
        known.to_string()
    } else {
        format!("DRS Setting ({setting_id_hex})")
    };

    let setting_value = match setting.setting_type {
        NVDRS_QWORD_TYPE => setting.current_value.as_qword().to_string(),
        NVDRS_WSTRING_TYPE => setting.current_value.as_wstring(),
        NVDRS_STRING_TYPE => setting.current_value.as_ansi_string(),
        NVDRS_BINARY_TYPE => setting.current_value.as_binary_hex(),
        _ => setting.current_value.as_dword().to_string(),
    };

    NipProfileSetting {
        setting_name_info,
        setting_id,
        setting_id_hex,
        setting_value,
        value_type: setting_type_to_str(setting.setting_type).to_string(),
    }
}

pub fn populate_nvdrs_setting(entry: &NipProfileSetting) -> Result<NvDrsSetting, String> {
    let mut out = NvDrsSetting::new();
    out.setting_id = entry.setting_id;
    out.setting_name = encode_wide_fixed(&entry.setting_name_info);
    out.setting_location = NVDRS_CURRENT_PROFILE_LOCATION;
    out.setting_type = setting_type_from_str(&entry.value_type);

    match out.setting_type {
        NVDRS_QWORD_TYPE => {
            let trimmed = entry.setting_value.trim();
            let val = if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
                u64::from_str_radix(hex.trim(), 16)
                    .map_err(|e| format!("Invalid Qword hex '{}': {e}", entry.setting_value))?
            } else {
                trimmed
                    .parse::<u64>()
                    .map_err(|e| format!("Invalid Qword value '{}': {e}", entry.setting_value))?
            };
            out.current_value.set_qword(val);
        }
        NVDRS_WSTRING_TYPE => {
            out.current_value.set_wstring(&entry.setting_value);
        }
        NVDRS_STRING_TYPE => {
            out.current_value.set_ansi_string(&entry.setting_value);
        }
        NVDRS_BINARY_TYPE => {
            if !out.current_value.set_binary_hex(&entry.setting_value) {
                return Err(format!("Invalid Binary hex payload '{}'", entry.setting_value));
            }
        }
        _ => {
            let trimmed = entry.setting_value.trim();
            let val = if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
                u32::from_str_radix(hex.trim(), 16)
                    .map_err(|e| format!("Invalid Dword hex '{}': {e}", entry.setting_value))?
            } else if let Ok(v) = trimmed.parse::<u32>() {
                v
            } else if let Ok(signed) = trimmed.parse::<i32>() {
                signed as u32
            } else {
                return Err(format!("Invalid Dword value '{}'", entry.setting_value));
            };
            out.current_value.set_dword(val);
        }
    }

    Ok(out)
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    const NVAPI_OK: i32 = 0;
    const NVAPI_END_ENUMERATION: i32 = -7;
    const NVAPI_INCOMPATIBLE_STRUCT_VERSION: i32 = -9;
    const NVAPI_ACCESS_DENIED: i32 = -5;
    const NVAPI_INVALID_USER_PRIVILEGE: i32 = -137;
    const NVAPI_EXECUTABLE_NOT_FOUND: i32 = -158;
    const NVAPI_PROFILE_NOT_FOUND: i32 = -163;
    const NVAPI_EXECUTABLE_ALREADY_IN_USE: i32 = -164;

    const ID_INITIALIZE: u32 = 0x0150_E828;
    const ID_UNLOAD: u32 = 0xD22B_DD7E;
    const ID_DRS_CREATE_SESSION: u32 = 0x0694_D52E;
    const ID_DRS_DESTROY_SESSION: u32 = 0xDAD9_CFF8;
    const ID_DRS_LOAD_SETTINGS: u32 = 0x375D_BD6B;
    const ID_DRS_SAVE_SETTINGS: u32 = 0xFCBC_7E14;
    const ID_DRS_CREATE_PROFILE: u32 = 0xCC17_6068;
    const ID_DRS_FIND_PROFILE_BY_NAME: u32 = 0x7E4A_9A0B;
    const ID_DRS_GET_PROFILE_INFO: u32 = 0x61CD_6FD6;
    const ID_DRS_GET_BASE_PROFILE: u32 = 0xDA84_66A0;
    const ID_DRS_CREATE_APPLICATION: u32 = 0x4347_A9DE;
    const ID_DRS_ENUM_APPLICATIONS: u32 = 0x7FA2_173A;
    const ID_DRS_FIND_APPLICATION_BY_NAME: u32 = 0xEEE5_66B2;
    const ID_DRS_ENUM_SETTINGS: u32 = 0xCFD6_983E;
    const ID_DRS_ENUM_SETTINGS_ALT: u32 = 0xAE30_39DA;
    const ID_DRS_SET_SETTING: u32 = 0x8A2C_F5F5;
    const ID_DRS_SET_SETTING_ALT: u32 = 0x577D_D202;
    const ID_DRS_DELETE_PROFILE_SETTING: u32 = 0xD20D_29DF;
    const ID_DRS_DELETE_PROFILE_SETTING_ALT: u32 = 0xE4A2_6362;

    type QueryInterfaceFn = unsafe extern "C" fn(u32) -> *const c_void;
    type InitializeFn = unsafe extern "C" fn() -> i32;
    type UnloadFn = unsafe extern "C" fn() -> i32;
    type CreateSessionFn = unsafe extern "C" fn(*mut usize) -> i32;
    type DestroySessionFn = unsafe extern "C" fn(usize) -> i32;
    type LoadSettingsFn = unsafe extern "C" fn(usize) -> i32;
    type SaveSettingsFn = unsafe extern "C" fn(usize) -> i32;
    type CreateProfileFn = unsafe extern "C" fn(usize, *mut NvDrsProfile, *mut usize) -> i32;
    type FindProfileByNameFn = unsafe extern "C" fn(usize, *mut u16, *mut usize) -> i32;
    type GetProfileInfoFn = unsafe extern "C" fn(usize, usize, *mut NvDrsProfile) -> i32;
    type GetBaseProfileFn = unsafe extern "C" fn(usize, *mut usize) -> i32;
    type CreateApplicationFn = unsafe extern "C" fn(usize, usize, *mut u8) -> i32;
    type EnumApplicationsFn =
        unsafe extern "C" fn(usize, usize, u32, *mut u32, *mut u8) -> i32;
    type FindApplicationByNameFn =
        unsafe extern "C" fn(usize, *mut u16, *mut usize, *mut u8) -> i32;
    type EnumSettingsFn =
        unsafe extern "C" fn(usize, usize, u32, *mut u32, *mut NvDrsSetting) -> i32;
    type SetSettingFn =
        unsafe extern "C" fn(usize, usize, *mut NvDrsSetting, u32, u32) -> i32;
    type DeleteProfileSettingFn = unsafe extern "C" fn(usize, usize, u32) -> i32;

    struct NvapiApi {
        _unload: Option<UnloadFn>,
        create_session: CreateSessionFn,
        destroy_session: DestroySessionFn,
        load_settings: LoadSettingsFn,
        save_settings: SaveSettingsFn,
        create_profile: CreateProfileFn,
        find_profile_by_name: FindProfileByNameFn,
        get_profile_info: GetProfileInfoFn,
        get_base_profile: GetBaseProfileFn,
        create_application: CreateApplicationFn,
        enum_applications: EnumApplicationsFn,
        find_application_by_name: FindApplicationByNameFn,
        enum_settings: EnumSettingsFn,
        set_setting: SetSettingFn,
        delete_profile_setting: DeleteProfileSettingFn,
    }

    // All resolved pointers live inside the permanently loaded nvapi64.dll module.
    unsafe impl Send for NvapiApi {}
    unsafe impl Sync for NvapiApi {}

    static NVAPI_CACHE: OnceLock<Result<NvapiApi, String>> = OnceLock::new();

    unsafe fn resolve_fn(qi: QueryInterfaceFn, id: u32) -> Option<*const c_void> {
        let ptr = qi(id);
        if ptr.is_null() {
            None
        } else {
            Some(ptr)
        }
    }

    fn get_api() -> Result<&'static NvapiApi, NvapiError> {
        let res = NVAPI_CACHE.get_or_init(|| unsafe {
            let dll_w: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
            let hmod = LoadLibraryW(dll_w.as_ptr());
            if hmod.is_null() {
                return Err("nvapi64.dll could not be loaded (NVIDIA driver absent).".to_string());
            }
            let proc = GetProcAddress(hmod, b"nvapi_QueryInterface\0".as_ptr());
            let Some(proc_ptr) = proc else {
                return Err("nvapi_QueryInterface symbol missing in nvapi64.dll.".to_string());
            };
            let qi: QueryInterfaceFn = std::mem::transmute(proc_ptr);

            let Some(init_ptr) = resolve_fn(qi, ID_INITIALIZE) else {
                return Err("NvAPI_Initialize could not be resolved.".to_string());
            };
            let initialize: InitializeFn = std::mem::transmute(init_ptr);
            let init_status = initialize();
            if init_status != NVAPI_OK {
                return Err(format!("NvAPI_Initialize returned status {init_status}."));
            }

            let unload = resolve_fn(qi, ID_UNLOAD).map(|p| std::mem::transmute(p));
            let create_session = std::mem::transmute(
                resolve_fn(qi, ID_DRS_CREATE_SESSION)
                    .ok_or("Missing DRS_CreateSession")?,
            );
            let destroy_session = std::mem::transmute(
                resolve_fn(qi, ID_DRS_DESTROY_SESSION)
                    .ok_or("Missing DRS_DestroySession")?,
            );
            let load_settings = std::mem::transmute(
                resolve_fn(qi, ID_DRS_LOAD_SETTINGS).ok_or("Missing DRS_LoadSettings")?,
            );
            let save_settings = std::mem::transmute(
                resolve_fn(qi, ID_DRS_SAVE_SETTINGS).ok_or("Missing DRS_SaveSettings")?,
            );
            let create_profile = std::mem::transmute(
                resolve_fn(qi, ID_DRS_CREATE_PROFILE)
                    .ok_or("Missing DRS_CreateProfile")?,
            );
            let find_profile_by_name = std::mem::transmute(
                resolve_fn(qi, ID_DRS_FIND_PROFILE_BY_NAME)
                    .ok_or("Missing DRS_FindProfileByName")?,
            );
            let get_profile_info = std::mem::transmute(
                resolve_fn(qi, ID_DRS_GET_PROFILE_INFO)
                    .ok_or("Missing DRS_GetProfileInfo")?,
            );
            let get_base_profile = std::mem::transmute(
                resolve_fn(qi, ID_DRS_GET_BASE_PROFILE)
                    .ok_or("Missing DRS_GetBaseProfile")?,
            );
            let create_application = std::mem::transmute(
                resolve_fn(qi, ID_DRS_CREATE_APPLICATION)
                    .ok_or("Missing DRS_CreateApplication")?,
            );
            let enum_applications = std::mem::transmute(
                resolve_fn(qi, ID_DRS_ENUM_APPLICATIONS)
                    .ok_or("Missing DRS_EnumApplications")?,
            );
            let find_application_by_name = std::mem::transmute(
                resolve_fn(qi, ID_DRS_FIND_APPLICATION_BY_NAME)
                    .ok_or("Missing DRS_FindApplicationByName")?,
            );
            let enum_settings = std::mem::transmute(
                resolve_fn(qi, ID_DRS_ENUM_SETTINGS)
                    .or_else(|| resolve_fn(qi, ID_DRS_ENUM_SETTINGS_ALT))
                    .ok_or("Missing DRS_EnumSettings")?,
            );
            let set_setting = std::mem::transmute(
                resolve_fn(qi, ID_DRS_SET_SETTING)
                    .or_else(|| resolve_fn(qi, ID_DRS_SET_SETTING_ALT))
                    .ok_or("Missing DRS_SetSetting")?,
            );
            let delete_profile_setting = std::mem::transmute(
                resolve_fn(qi, ID_DRS_DELETE_PROFILE_SETTING)
                    .or_else(|| resolve_fn(qi, ID_DRS_DELETE_PROFILE_SETTING_ALT))
                    .ok_or("Missing DRS_DeleteProfileSetting")?,
            );

            Ok(NvapiApi {
                _unload: unload,
                create_session,
                destroy_session,
                load_settings,
                save_settings,
                create_profile,
                find_profile_by_name,
                get_profile_info,
                get_base_profile,
                create_application,
                enum_applications,
                find_application_by_name,
                enum_settings,
                set_setting,
                delete_profile_setting,
            })
        });

        match res {
            Ok(api) => Ok(api),
            Err(msg) => Err(NvapiError::Unavailable(msg.clone())),
        }
    }

    struct DrsSession<'a> {
        api: &'a NvapiApi,
        handle: usize,
    }

    impl<'a> DrsSession<'a> {
        fn open(api: &'a NvapiApi) -> Result<Self, NvapiError> {
            let mut handle: usize = 0;
            let status = unsafe { (api.create_session)(&mut handle) };
            if status != NVAPI_OK || handle == 0 {
                return Err(NvapiError::Failed(format!(
                    "DRS_CreateSession failed with status {status}"
                )));
            }
            let load_status = unsafe { (api.load_settings)(handle) };
            if load_status != NVAPI_OK {
                unsafe {
                    let _ = (api.destroy_session)(handle);
                }
                return Err(NvapiError::Failed(format!(
                    "DRS_LoadSettings failed with status {load_status}"
                )));
            }
            Ok(Self { api, handle })
        }
    }

    impl<'a> Drop for DrsSession<'a> {
        fn drop(&mut self) {
            unsafe {
                let _ = (self.api.destroy_session)(self.handle);
            }
        }
    }

    fn is_privilege_error(status: i32) -> bool {
        status == NVAPI_INVALID_USER_PRIVILEGE || status == NVAPI_ACCESS_DENIED
    }

    fn find_app_profile(
        session: &DrsSession<'_>,
        exe: &str,
    ) -> Option<usize> {
        let trimmed = exe.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut candidates = vec![trimmed.to_string()];
        if let Some(base) = std::path::Path::new(trimmed)
            .file_name()
            .and_then(|s| s.to_str())
        {
            if !base.eq_ignore_ascii_case(trimmed) {
                candidates.push(base.to_string());
            }
        }

        for candidate in candidates {
            let mut name_buf = encode_wide_fixed::<NVAPI_UNICODE_STRING_MAX>(&candidate);
            let mut profile_handle: usize = 0;
            let mut app_v4 = NvDrsApplicationV4::new();
            let status = unsafe {
                (session.api.find_application_by_name)(
                    session.handle,
                    name_buf.as_mut_ptr(),
                    &mut profile_handle,
                    &mut app_v4 as *mut NvDrsApplicationV4 as *mut u8,
                )
            };
            if status == NVAPI_OK && profile_handle != 0 {
                return Some(profile_handle);
            }
            if status == NVAPI_INCOMPATIBLE_STRUCT_VERSION {
                let mut app_v1 = NvDrsApplicationV1::new();
                let status_v1 = unsafe {
                    (session.api.find_application_by_name)(
                        session.handle,
                        name_buf.as_mut_ptr(),
                        &mut profile_handle,
                        &mut app_v1 as *mut NvDrsApplicationV1 as *mut u8,
                    )
                };
                if status_v1 == NVAPI_OK && profile_handle != 0 {
                    return Some(profile_handle);
                }
            }
        }
        None
    }

    fn find_profile_by_name(session: &DrsSession<'_>, name: &str) -> Option<usize> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut name_buf = encode_wide_fixed::<NVAPI_UNICODE_STRING_MAX>(trimmed);
        let mut handle: usize = 0;
        let status = unsafe {
            (session.api.find_profile_by_name)(session.handle, name_buf.as_mut_ptr(), &mut handle)
        };
        if status == NVAPI_OK && handle != 0 {
            Some(handle)
        } else {
            None
        }
    }

    fn enum_profile_apps(session: &DrsSession<'_>, profile_handle: usize) -> Vec<String> {
        let mut apps = Vec::new();
        let mut start_idx = 0u32;
        loop {
            let mut count = 16u32;
            let mut buf = vec![NvDrsApplicationV4::new(); count as usize];
            let status = unsafe {
                (session.api.enum_applications)(
                    session.handle,
                    profile_handle,
                    start_idx,
                    &mut count,
                    buf.as_mut_ptr() as *mut u8,
                )
            };
            if status == NVAPI_INCOMPATIBLE_STRUCT_VERSION {
                let mut count_v1 = 16u32;
                let mut buf_v1 = vec![NvDrsApplicationV1::new(); count_v1 as usize];
                let st_v1 = unsafe {
                    (session.api.enum_applications)(
                        session.handle,
                        profile_handle,
                        start_idx,
                        &mut count_v1,
                        buf_v1.as_mut_ptr() as *mut u8,
                    )
                };
                if st_v1 != NVAPI_OK && st_v1 != NVAPI_END_ENUMERATION {
                    break;
                }
                if count_v1 == 0 {
                    break;
                }
                for item in buf_v1.iter().take(count_v1 as usize) {
                    let s = decode_wide_fixed(&item.app_name);
                    if !s.trim().is_empty() {
                        apps.push(s.trim().to_string());
                    }
                }
                if st_v1 == NVAPI_END_ENUMERATION {
                    break;
                }
                start_idx += count_v1;
                continue;
            }
            if status != NVAPI_OK && status != NVAPI_END_ENUMERATION {
                break;
            }
            if count == 0 {
                break;
            }
            for item in buf.iter().take(count as usize) {
                let s = decode_wide_fixed(&item.app_name);
                if !s.trim().is_empty() {
                    apps.push(s.trim().to_string());
                }
            }
            if status == NVAPI_END_ENUMERATION {
                break;
            }
            start_idx += count;
        }
        apps
    }

    fn enum_raw_settings(
        session: &DrsSession<'_>,
        profile_handle: usize,
    ) -> Result<Vec<NvDrsSetting>, NvapiError> {
        let mut collected = Vec::new();
        let mut start_idx = 0u32;
        loop {
            let mut count = 64u32;
            let mut buf = vec![NvDrsSetting::new(); count as usize];
            let status = unsafe {
                (session.api.enum_settings)(
                    session.handle,
                    profile_handle,
                    start_idx,
                    &mut count,
                    buf.as_mut_ptr(),
                )
            };
            if status == NVAPI_END_ENUMERATION && count == 0 {
                break;
            }
            if status != NVAPI_OK && status != NVAPI_END_ENUMERATION {
                return Err(NvapiError::Failed(format!(
                    "DRS_EnumSettings returned status {status}"
                )));
            }
            if count == 0 {
                break;
            }
            collected.extend_from_slice(&buf[..(count as usize).min(buf.len())]);
            if status == NVAPI_END_ENUMERATION {
                break;
            }
            start_idx += count;
        }
        Ok(collected)
    }

    pub fn read_profile_via_nvapi(
        profile_name: Option<&str>,
        executable: Option<&str>,
        is_global: bool,
    ) -> Result<Option<NipProfile>, NvapiError> {
        let api = get_api()?;
        let session = DrsSession::open(api)?;

        let profile_handle = if is_global {
            let mut handle: usize = 0;
            let status = unsafe { (api.get_base_profile)(session.handle, &mut handle) };
            if status != NVAPI_OK || handle == 0 {
                return Err(NvapiError::Failed(format!(
                    "DRS_GetBaseProfile failed with status {status}"
                )));
            }
            handle
        } else {
            let found = executable
                .and_then(|exe| find_app_profile(&session, exe))
                .or_else(|| profile_name.and_then(|name| find_profile_by_name(&session, name)));
            let Some(handle) = found else {
                // Critical bugfix: NEVER fall back to Base/Global profile for per-game targets.
                return Ok(None);
            };
            handle
        };

        let mut info = NvDrsProfile::new();
        let info_status = unsafe { (api.get_profile_info)(session.handle, profile_handle, &mut info) };
        let resolved_name = if info_status == NVAPI_OK {
            let n = decode_wide_fixed(&info.profile_name);
            if n.trim().is_empty() {
                if is_global {
                    "Base Profile".to_string()
                } else {
                    profile_name.unwrap_or("Game Profile").to_string()
                }
            } else {
                n.trim().to_string()
            }
        } else if is_global {
            "Base Profile".to_string()
        } else {
            profile_name.unwrap_or("Game Profile").to_string()
        };

        let raw_settings = enum_raw_settings(&session, profile_handle)?;
        let settings = raw_settings
            .into_iter()
            .filter(|s| {
                if is_global {
                    s.setting_location == NVDRS_CURRENT_PROFILE_LOCATION || s.is_current_predefined == 0
                } else {
                    s.setting_location == NVDRS_CURRENT_PROFILE_LOCATION
                }
            })
            .map(|s| nvdrs_setting_to_nip(&s))
            .collect();

        let executables = if is_global {
            Vec::new()
        } else {
            enum_profile_apps(&session, profile_handle)
        };

        Ok(Some(NipProfile {
            profile_name: resolved_name,
            executables,
            settings,
        }))
    }

    pub fn apply_profile_via_nvapi(
        profile: &NipProfile,
        delete_unlisted: bool,
    ) -> Result<String, NvapiError> {
        let api = get_api()?;
        let session = DrsSession::open(api)?;

        let lower_name = profile.profile_name.trim().to_ascii_lowercase();
        let is_base = profile.executables.is_empty()
            && (lower_name.is_empty()
                || lower_name.contains("base profile")
                || lower_name.contains("global"));

        let mut profile_handle: usize = 0;
        let mut resolved_name = if is_base {
            "Base Profile".to_string()
        } else {
            profile.profile_name.trim().to_string()
        };

        if is_base {
            let st = unsafe { (api.get_base_profile)(session.handle, &mut profile_handle) };
            if st != NVAPI_OK || profile_handle == 0 {
                return Err(NvapiError::Failed(format!(
                    "DRS_GetBaseProfile failed with status {st}"
                )));
            }
        } else {
            for exe in &profile.executables {
                if let Some(h) = find_app_profile(&session, exe) {
                    profile_handle = h;
                    break;
                }
            }
            if profile_handle == 0 {
                if let Some(h) = find_profile_by_name(&session, &resolved_name) {
                    profile_handle = h;
                }
            }
            if profile_handle == 0 {
                if resolved_name.is_empty() {
                    resolved_name = profile
                        .executables
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "Custom Profile".to_string());
                }
                let mut new_prof = NvDrsProfile::new();
                new_prof.profile_name = encode_wide_fixed(&resolved_name);
                let st = unsafe {
                    (api.create_profile)(session.handle, &mut new_prof, &mut profile_handle)
                };
                if is_privilege_error(st) {
                    return Err(NvapiError::RequiresAdmin);
                }
                if st != NVAPI_OK || profile_handle == 0 {
                    return Err(NvapiError::Failed(format!(
                        "DRS_CreateProfile failed with status {st}"
                    )));
                }
            }

            let existing_apps: std::collections::HashSet<String> =
                enum_profile_apps(&session, profile_handle)
                    .into_iter()
                    .map(|a| a.to_ascii_lowercase())
                    .collect();

            for exe in &profile.executables {
                let exe_clean = exe.trim();
                if exe_clean.is_empty()
                    || existing_apps.contains(&exe_clean.to_ascii_lowercase())
                {
                    continue;
                }
                let mut app_v4 = NvDrsApplicationV4::new();
                app_v4.app_name = encode_wide_fixed(exe_clean);
                app_v4.user_friendly_name = encode_wide_fixed(&resolved_name);
                let mut st = unsafe {
                    (api.create_application)(
                        session.handle,
                        profile_handle,
                        &mut app_v4 as *mut NvDrsApplicationV4 as *mut u8,
                    )
                };
                if st == NVAPI_INCOMPATIBLE_STRUCT_VERSION {
                    let mut app_v1 = NvDrsApplicationV1::new();
                    app_v1.app_name = encode_wide_fixed(exe_clean);
                    app_v1.user_friendly_name = encode_wide_fixed(&resolved_name);
                    st = unsafe {
                        (api.create_application)(
                            session.handle,
                            profile_handle,
                            &mut app_v1 as *mut NvDrsApplicationV1 as *mut u8,
                        )
                    };
                }
                if is_privilege_error(st) {
                    return Err(NvapiError::RequiresAdmin);
                }
                if st != NVAPI_OK && st != NVAPI_EXECUTABLE_ALREADY_IN_USE {
                    return Err(NvapiError::Failed(format!(
                        "DRS_CreateApplication failed for '{exe_clean}' with status {st}"
                    )));
                }
            }
        }

        if delete_unlisted {
            let keep_ids: std::collections::HashSet<u32> =
                profile.settings.iter().map(|s| s.setting_id).collect();
            if let Ok(existing) = enum_raw_settings(&session, profile_handle) {
                for cur in existing {
                    if cur.setting_location == NVDRS_CURRENT_PROFILE_LOCATION
                        && !keep_ids.contains(&cur.setting_id)
                    {
                        let st = unsafe {
                            (api.delete_profile_setting)(
                                session.handle,
                                profile_handle,
                                cur.setting_id,
                            )
                        };
                        if is_privilege_error(st) {
                            return Err(NvapiError::RequiresAdmin);
                        }
                    }
                }
            }
        }

        for entry in &profile.settings {
            let mut drs_setting =
                populate_nvdrs_setting(entry).map_err(NvapiError::Failed)?;
            let st = unsafe {
                (api.set_setting)(session.handle, profile_handle, &mut drs_setting, 0, 0)
            };
            if is_privilege_error(st) {
                return Err(NvapiError::RequiresAdmin);
            }
            if st != NVAPI_OK {
                return Err(NvapiError::Failed(format!(
                    "DRS_SetSetting failed for 0x{:08X} with status {st}",
                    entry.setting_id
                )));
            }
        }

        let save_st = unsafe { (api.save_settings)(session.handle) };
        if is_privilege_error(save_st) {
            return Err(NvapiError::RequiresAdmin);
        }
        if save_st != NVAPI_OK {
            let _ = NVAPI_EXECUTABLE_NOT_FOUND;
            let _ = NVAPI_PROFILE_NOT_FOUND;
            return Err(NvapiError::Failed(format!(
                "DRS_SaveSettings failed with status {save_st}"
            )));
        }

        Ok(resolved_name)
    }
}

pub fn read_profile_via_nvapi(
    profile_name: Option<&str>,
    executable: Option<&str>,
    is_global: bool,
) -> Result<Option<NipProfile>, NvapiError> {
    #[cfg(windows)]
    {
        win::read_profile_via_nvapi(profile_name, executable, is_global)
    }
    #[cfg(not(windows))]
    {
        let _ = (profile_name, executable, is_global);
        Err(NvapiError::Unavailable(
            "NVAPI DRS requires Windows.".to_string(),
        ))
    }
}

pub fn apply_profile_via_nvapi(
    profile: &NipProfile,
    delete_unlisted: bool,
) -> Result<String, NvapiError> {
    #[cfg(windows)]
    {
        win::apply_profile_via_nvapi(profile, delete_unlisted)
    }
    #[cfg(not(windows))]
    {
        let _ = (profile, delete_unlisted);
        Err(NvapiError::Unavailable(
            "NVAPI DRS requires Windows.".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn nvapi_struct_sizes_match_upstream_abi() {
        assert_eq!(size_of::<NvDrsSettingUnion>(), 4100);
        assert_eq!(size_of::<NvDrsSetting>(), 12320);
        assert_eq!(size_of::<NvDrsProfile>(), 4116);
        assert_eq!(size_of::<NvDrsApplicationV4>(), 20492);
        assert_eq!(size_of::<NvDrsApplicationV1>(), 12296);
        assert_eq!(NVDRS_SETTING_VER, 0x0001_3020);
        assert_eq!(NVDRS_PROFILE_VER, 0x0001_1014);
        assert_eq!(NVDRS_APPLICATION_VER_V4, 0x0004_500C);
        assert_eq!(NVDRS_APPLICATION_VER_V1, 0x0001_3008);
    }

    #[test]
    fn drs_setting_union_encodes_and_decodes_all_types() {
        let dword_entry = NipProfileSetting {
            setting_name_info: "NVIDIA Smooth Motion".to_string(),
            setting_id: 0xB0D3_84C0,
            setting_id_hex: "0xB0D384C0".to_string(),
            setting_value: "1".to_string(),
            value_type: "Dword".to_string(),
        };
        let drs_dword = populate_nvdrs_setting(&dword_entry).unwrap();
        assert_eq!(drs_dword.current_value.as_dword(), 1);
        assert_eq!(nvdrs_setting_to_nip(&drs_dword).setting_value, "1");

        let qword_entry = NipProfileSetting {
            setting_name_info: "rBAR - Size Limit".to_string(),
            setting_id: 0x000F_00FF,
            setting_id_hex: "0x000F00FF".to_string(),
            setting_value: "0x40000000".to_string(),
            value_type: "Qword".to_string(),
        };
        let drs_qword = populate_nvdrs_setting(&qword_entry).unwrap();
        assert_eq!(drs_qword.current_value.as_qword(), 0x4000_0000);
        assert_eq!(
            nvdrs_setting_to_nip(&drs_qword).setting_value,
            (0x4000_0000u64).to_string()
        );

        let wstr_entry = NipProfileSetting {
            setting_name_info: "Custom String".to_string(),
            setting_id: 0x1234_5678,
            setting_id_hex: "0x12345678".to_string(),
            setting_value: "ngx_dlss_preset_k".to_string(),
            value_type: "String".to_string(),
        };
        let drs_wstr = populate_nvdrs_setting(&wstr_entry).unwrap();
        assert_eq!(
            nvdrs_setting_to_nip(&drs_wstr).setting_value,
            "ngx_dlss_preset_k"
        );
    }
}
