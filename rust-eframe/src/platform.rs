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
    let dialog = match kind {
        Picker::Folder => "$d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.ShowNewFolderButton = $false",
        Picker::Exe => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Windows applications (*.exe)|*.exe'",
        Picker::Nip => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Inspector profiles (*.nip)|*.nip'",
        Picker::Artwork => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Artwork (*.png;*.jpg;*.jpeg)|*.png;*.jpg;*.jpeg'",
        Picker::Dll => "$d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'DLSS DLLs (*.dll)|*.dll'",
        Picker::SaveNip => "$d = New-Object System.Windows.Forms.SaveFileDialog; $d.Filter = 'Inspector profiles (*.nip)|*.nip'; $d.DefaultExt = 'nip'; $d.FileName = 'profile.nip'",
    };
    let property = if matches!(kind, Picker::Folder) {
        "SelectedPath"
    } else {
        "FileName"
    };
    let script = format!(
        "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); Add-Type -AssemblyName System.Windows.Forms; {dialog}; if ($d.ShowDialog() -eq 'OK') {{ [Console]::Write($d.{property}) }}; $d.Dispose()"
    );
    let output = powershell(&script, &[])?;
    let path = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
    Ok((!path.is_empty()).then(|| PathBuf::from(path)))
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
