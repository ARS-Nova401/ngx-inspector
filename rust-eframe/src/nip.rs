use crate::{
    drs::{Entry, Value},
    platform,
};
use std::{collections::BTreeMap, path::Path};

#[derive(serde::Deserialize)]
struct XmlProfile {
    name: String,
    executables: Vec<String>,
    settings: Vec<XmlSetting>,
}

#[derive(serde::Deserialize)]
struct XmlSetting {
    id: String,
    kind: String,
    value: String,
}

pub struct Profile {
    pub name: String,
    pub executables: Vec<String>,
    pub settings: BTreeMap<u32, Option<Value>>,
}

fn unsigned(value: &str) -> Result<u64, String> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).map_err(|error| error.to_string())
    } else {
        value.parse::<u64>().map_err(|error| error.to_string())
    }
}

pub fn dword(value: &str) -> Result<u32, String> {
    u32::try_from(unsigned(value)?).map_err(|error| error.to_string())
}

pub fn read(path: &Path) -> Result<Vec<Profile>, String> {
    let script = r#"
        $ErrorActionPreference='Stop'
        [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
        $settings = New-Object System.Xml.XmlReaderSettings
        $settings.DtdProcessing = [System.Xml.DtdProcessing]::Prohibit
        $settings.XmlResolver = $null
        $settings.MaxCharactersInDocument = 5000000
        $xml = New-Object System.Xml.XmlDocument
        $xml.XmlResolver = $null
        $stream = [IO.File]::OpenRead($env:NGX_PATH_0)
        try {
            $reader = [System.Xml.XmlReader]::Create($stream, $settings)
            try { $xml.Load($reader) } finally { $reader.Dispose() }
        } finally { $stream.Dispose() }
        $profiles = @($xml.SelectNodes('/ArrayOfProfile/Profile') | ForEach-Object {
            $values = @($_.SelectNodes('Settings/ProfileSetting') | ForEach-Object {
                $kind = [string]$_.SelectSingleNode('ValueType').InnerText
                $value = [string]$_.SelectSingleNode('SettingValue').InnerText
                if ($kind -eq 'Binary') {
                    $value = ([Convert]::FromBase64String($value) | ForEach-Object { $_.ToString('x2') }) -join ''
                }
                @{ id = [string]$_.SelectSingleNode('SettingID').InnerText; kind = $kind; value = $value }
            })
            @{ name = [string]$_.SelectSingleNode('ProfileName').InnerText
               executables = @($_.SelectNodes('Executeables/string') | ForEach-Object { $_.InnerText })
               settings = $values }
        })
        ConvertTo-Json -InputObject $profiles -Depth 6 -Compress
    "#;
    let output = platform::powershell(script, &[path])?;
    let profiles: Vec<XmlProfile> =
        serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    if profiles.is_empty() {
        return Err("No NVIDIA Profile Inspector profiles were found in this .nip.".into());
    }
    profiles
        .into_iter()
        .map(|profile| {
            let mut settings = BTreeMap::new();
            for setting in profile.settings {
                let id = dword(&setting.id)?;
                let value = match setting.kind.to_ascii_lowercase().as_str() {
                    "" | "dword" => Value::Dword(dword(&setting.value)?),
                    "qword" => Value::Qword(unsigned(&setting.value)?),
                    "ansistring" => Value::Ansi(setting.value.into_bytes()),
                    "string" | "wstring" | "unicodestring" => Value::Wide(setting.value),
                    "binary" => {
                        let bytes = setting.value.as_bytes();
                        if bytes.len() % 2 != 0 {
                            return Err("Invalid binary preset value.".into());
                        }
                        let data = bytes
                            .chunks_exact(2)
                            .map(|pair| {
                                u8::from_str_radix(
                                    std::str::from_utf8(pair).map_err(|error| error.to_string())?,
                                    16,
                                )
                                .map_err(|error| error.to_string())
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        Value::Binary(data)
                    }
                    _ => {
                        return Err(format!(
                            "Unsupported .nip type {} for {id:#x}.",
                            setting.kind
                        ))
                    }
                };
                settings.insert(id, Some(value));
            }
            Ok(Profile {
                name: profile.name,
                executables: profile.executables,
                settings,
            })
        })
        .collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let a = usize::from(chunk[0]);
        let b = usize::from(chunk.get(1).copied().unwrap_or(0));
        let c = usize::from(chunk.get(2).copied().unwrap_or(0));
        text.push(ALPHABET[a >> 2] as char);
        text.push(ALPHABET[(a & 3) << 4 | b >> 4] as char);
        text.push(if chunk.len() > 1 {
            ALPHABET[(b & 15) << 2 | c >> 6] as char
        } else {
            '='
        });
        text.push(if chunk.len() > 2 {
            ALPHABET[c & 63] as char
        } else {
            '='
        });
    }
    text
}

pub fn write(
    path: &Path,
    title: &str,
    exe: &Path,
    entries: &BTreeMap<u32, Entry>,
) -> Result<(), String> {
    let image = exe
        .file_name()
        .and_then(|image| image.to_str())
        .ok_or("Invalid executable.")?;
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-16\"?>\r\n<ArrayOfProfile><Profile><ProfileName>{}</ProfileName><Executeables><string>{}</string></Executeables><Settings>\r\n",
        escape(title), escape(image)
    );
    for (&id, entry) in entries.iter().filter(|(_, entry)| entry.local) {
        let (kind, value) = match &entry.value {
            Value::Dword(value) => ("Dword", value.to_string()),
            Value::Qword(value) => ("Qword", value.to_string()),
            Value::Binary(value) => ("Binary", base64(value)),
            Value::Wide(value) => ("String", escape(value)),
            Value::Ansi(value) => (
                "AnsiString",
                escape(std::str::from_utf8(value).map_err(|_| {
                    format!("Setting {id:#x} contains ANSI bytes this export cannot represent.")
                })?),
            ),
        };
        use std::fmt::Write;
        let _ = writeln!(xml, "<ProfileSetting><SettingNameInfo>{}</SettingNameInfo><SettingID>{id}</SettingID><SettingValue>{value}</SettingValue><ValueType>{kind}</ValueType></ProfileSetting>", escape(&entry.name));
    }
    xml.push_str("</Settings></Profile></ArrayOfProfile>");
    let bytes: Vec<_> = [0xff, 0xfe]
        .into_iter()
        .chain(xml.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    platform::atomic_write(path, &bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_unicode_xml_and_non_dword_settings() {
        let path = std::env::temp_dir().join(format!("ngx-test-{}.nip", std::process::id()));
        let entry = |value| Entry {
            value,
            name: "A & B".into(),
            local: true,
            predefined: false,
        };
        let entries = BTreeMap::from([
            (1, entry(Value::Dword(u32::MAX))),
            (2, entry(Value::Wide("Jäger <Test>".into()))),
            (3, entry(Value::Binary(vec![1, 200, 0]))),
            (4, entry(Value::Qword(u64::MAX))),
        ]);
        write(&path, "Ä & B", Path::new("game.exe"), &entries).unwrap();
        let profiles = read(&path);
        let _ = std::fs::remove_file(path);
        let profiles = profiles.unwrap();
        assert_eq!(profiles[0].name, "Ä & B");
        assert_eq!(profiles[0].executables, ["game.exe"]);
        for (id, value) in entries {
            assert_eq!(profiles[0].settings.get(&id), Some(&Some(value.value)));
        }
    }
}
