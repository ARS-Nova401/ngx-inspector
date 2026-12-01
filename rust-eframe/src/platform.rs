use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

use std::os::windows::{ffi::OsStrExt, fs::MetadataExt, process::CommandExt};

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

#[link(name = "kernel32")]
extern "system" {
    fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
}

pub fn system_tool(name: &str) -> Command {
    let root =
        env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let mut command = Command::new(root.join("System32").join(name));
    command.creation_flags(0x0800_0000);
    command
}

pub fn powershell(script: &str, paths: &[&Path]) -> Result<Output, String> {
    let mut command = system_tool(r"WindowsPowerShell\v1.0\powershell.exe");
    let modules = Path::new(command.get_program()).with_file_name("Modules");
    // Run the system cmdlets even when the app was started by PowerShell 7 or a custom shell.
    command.env("PSModulePath", modules);
    command.args(["-NoLogo", "-NoProfile", "-STA", "-Command", script]);
    for (index, path) in paths.iter().enumerate() {
        command.env(format!("NGX_PATH_{index}"), path);
    }
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(output)
}

#[derive(Clone, Copy)]
pub enum Picker {
    Folder,
    Exe,
    Nip,
    Artwork,
    Dll,
    SaveNip,
}

pub fn pick(kind: Picker) -> Result<Option<PathBuf>, String> {
    if matches!(kind, Picker::Folder) {
        return folder_dialog();
    }
    let dialog = match kind {
        Picker::Folder => unreachable!(),
        Picker::Exe => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Windows applications (*.exe)|*.exe'",
        Picker::Nip => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Inspector profiles (*.nip)|*.nip'",
        Picker::Artwork => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Artwork (*.png;*.jpg;*.jpeg)|*.png;*.jpg;*.jpeg'",
        Picker::Dll => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'DLSS DLLs (*.dll)|*.dll'",
        Picker::SaveNip => "$d = New-Object System.Windows.Forms.SaveFileDialog; $d.Filter = 'Inspector profiles (*.nip)|*.nip'; $d.DefaultExt = 'nip'; $d.FileName = 'profile.nip'",
    };
    let script = format!(
        "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); Add-Type -AssemblyName System.Windows.Forms; {dialog}; if ($d.ShowDialog() -eq 'OK') {{ [Console]::Write($d.FileName) }}; $d.Dispose()"
    );
    let output = powershell(&script, &[])?;
    let path = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
    Ok((!path.is_empty()).then(|| PathBuf::from(path)))
}

fn folder_dialog() -> Result<Option<PathBuf>, String> {
    use std::{ffi::c_void, os::windows::ffi::OsStringExt, ptr::null_mut};
    type Interface = *mut *const *const c_void;

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, apartment: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            class: *const Guid,
            outer: *mut c_void,
            context: u32,
            iid: *const Guid,
            result: *mut Interface,
        ) -> i32;
        fn CoTaskMemFree(memory: *mut c_void);
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    struct Com(Interface);
    impl Drop for Com {
        fn drop(&mut self) {
            let release: unsafe extern "system" fn(Interface) -> u32 =
                unsafe { std::mem::transmute(*(*self.0).add(2)) };
            unsafe {
                release(self.0);
            }
        }
    }
    let check = |hr: i32| {
        if hr < 0 {
            Err(format!(
                "Windows folder picker failed (0x{:08X}). Enter the folder path directly.",
                hr as u32
            ))
        } else {
            Ok(())
        }
    };
    check(unsafe { CoInitializeEx(null_mut(), 2) })?;
    let _apartment = Apartment;
    let class = Guid(
        0xDC1C5A9C,
        0xE88A,
        0x4DDE,
        [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
    );
    let iid = Guid(
        0xD57C7288,
        0xD4AD,
        0x4768,
        [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
    );
    let mut raw = null_mut();
    check(unsafe { CoCreateInstance(&class, null_mut(), 1, &iid, &mut raw) })?;
    let dialog = Com(raw);

    // IFileOpenDialog inherits IModalWindow and IFileDialog. IShellItem::GetDisplayName is slot 5.
    unsafe {
        let show: unsafe extern "system" fn(Interface, isize) -> i32 =
            std::mem::transmute(*(*raw).add(3));
        let set_options: unsafe extern "system" fn(Interface, u32) -> i32 =
            std::mem::transmute(*(*raw).add(9));
        let get_options: unsafe extern "system" fn(Interface, *mut u32) -> i32 =
            std::mem::transmute(*(*raw).add(10));
        let get_result: unsafe extern "system" fn(Interface, *mut Interface) -> i32 =
            std::mem::transmute(*(*raw).add(20));
        let mut options = 0;
        check(get_options(dialog.0, &mut options))?;
        check(set_options(dialog.0, options | 0x20 | 0x40 | 0x800))?;
        let result = show(dialog.0, 0);
        if result as u32 == 0x8007_04C7 {
            return Ok(None);
        }
        check(result)?;
        let mut item = null_mut();
        check(get_result(dialog.0, &mut item))?;
        let item = Com(item);
        let name: unsafe extern "system" fn(Interface, u32, *mut *mut u16) -> i32 =
            std::mem::transmute(*(*item.0).add(5));
        let mut wide = null_mut();
        check(name(item.0, 0x8005_8000, &mut wide))?;
        let len = (0..).find(|&index| *wide.add(index) == 0).unwrap();
        let path = PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(
            wide, len,
        )));
        CoTaskMemFree(wide.cast());
        Ok(Some(path))
    }
}

pub fn file_version(path: &Path) -> Option<String> {
    use std::{ffi::c_void, ptr::null_mut};
    #[link(name = "version")]
    extern "system" {
        fn GetFileVersionInfoSizeW(file: *const u16, handle: *mut u32) -> u32;
        fn GetFileVersionInfoW(file: *const u16, handle: u32, size: u32, data: *mut c_void) -> i32;
        fn VerQueryValueW(
            data: *const c_void,
            key: *const u16,
            value: *mut *mut c_void,
            len: *mut u32,
        ) -> i32;
    }
    let file: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut ignored = 0;
    let size = unsafe { GetFileVersionInfoSizeW(file.as_ptr(), &mut ignored) };
    if !(1..=4_000_000).contains(&size) {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(file.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let mut value = null_mut();
    let mut length = 0;
    if unsafe {
        VerQueryValueW(
            data.as_ptr().cast(),
            [92u16, 0].as_ptr(),
            &mut value,
            &mut length,
        )
    } == 0
        || length < 52
    {
        return None;
    }
    let fields = value.cast::<u32>();
    let [signature, high, low] = unsafe {
        [
            fields.read_unaligned(),
            fields.add(2).read_unaligned(),
            fields.add(3).read_unaligned(),
        ]
    };
    (signature == 0xFEEF04BD && (high != 0 || low != 0)).then(|| {
        format!(
            "{}.{}.{}.{}",
            high >> 16,
            high & 0xFFFF,
            low >> 16,
            low & 0xFFFF
        )
    })
}

pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("File has no parent directory"))?;
    fs::create_dir_all(parent)?;
    let nonce = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(".ngx-{}-{nonce}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        replace(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub fn replace(from: &Path, to: &Path) -> io::Result<()> {
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let from = wide(from);
    let to = wide(to);
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn read_bounded(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Expected a regular file"));
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(io::Error::other("File exceeds the size limit"));
    }
    Ok(bytes)
}

pub fn is_reparse(metadata: &fs::Metadata) -> bool {
    metadata.file_attributes() & 0x400 != 0
}

pub fn sha256(bytes: &[u8]) -> Result<String, String> {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptHash(
            algorithm: *mut std::ffi::c_void,
            secret: *const u8,
            secret_size: u32,
            input: *const u8,
            size: u32,
            output: *mut u8,
            output_size: u32,
        ) -> i32;
    }
    // BCRYPT_SHA256_ALG_HANDLE, defined by bcrypt.h since Windows 10.
    let mut digest = [0u8; 32];
    let size = u32::try_from(bytes.len()).map_err(|_| "File too large to hash")?;
    let result = unsafe {
        BCryptHash(
            0x41 as _,
            std::ptr::null(),
            0,
            bytes.as_ptr(),
            size,
            digest.as_mut_ptr(),
            32,
        )
    };
    if result != 0 {
        return Err(format!("Windows SHA-256 failed ({result:#x})"));
    }
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn processes_running(executables: &[PathBuf]) -> Result<bool, String> {
    let names = executables
        .iter()
        .filter_map(|exe| exe.file_name())
        .map(|name| name.to_string_lossy().to_lowercase())
        .collect::<std::collections::BTreeSet<_>>();
    if names.is_empty() {
        return Err("No executable is registered for this game.".into());
    }
    let script = "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); Get-CimInstance Win32_Process -Property Name -ErrorAction Stop | ForEach-Object { $_.Name }";
    let output = powershell(script, &[])?;
    if !output.status.success() {
        return Err("Windows could not query running games.".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|name| names.contains(&name.trim().to_lowercase())))
}

pub fn pe_machine(path: &Path) -> Result<u16, String> {
    use std::io::{Read, Seek, SeekFrom};
    let parse = (|| -> io::Result<u16> {
        let mut file = fs::File::open(path)?;
        let mut header = [0; 64];
        file.read_exact(&mut header)?;
        if &header[..2] != b"MZ" {
            return Err(io::Error::other("Missing DOS header"));
        }
        let offset = u32::from_le_bytes(header[60..64].try_into().unwrap());
        file.seek(SeekFrom::Start(u64::from(offset)))?;
        let mut pe = [0; 6];
        file.read_exact(&mut pe)?;
        if &pe[..4] != b"PE\0\0" {
            return Err(io::Error::other("Missing Windows PE header"));
        }
        Ok(u16::from_le_bytes([pe[4], pe[5]]))
    })();
    parse.map_err(|error| format!("{}: {error}", path.display()))
}
