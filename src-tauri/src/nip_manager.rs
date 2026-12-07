use crate::inspector::{apply_nip_profile_to_driver, apply_nip_profile_to_driver_with_mode, export_customized_profiles_to_temp};
use crate::models::{BackupRestoreDiff, BackupRestoreDiffItem};
use crate::nvapi::read_profile_via_nvapi;
use crate::scanner::slugify;
use crate::storage::AppPaths;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BACKUPS_PER_PROFILE: usize = 25;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NipProfileSetting {
    pub setting_name_info: String,
    pub setting_id: u32,
    pub setting_id_hex: String,
    pub setting_value: String,
    pub value_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NipProfile {
    pub profile_name: String,
    pub executables: Vec<String>,
    pub settings: Vec<NipProfileSetting>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NipDiffItem {
    pub setting_id: u32,
    pub setting_id_hex: String,
    pub setting_name: String,
    pub value_type: String,
    /// "Added" | "Modified" | "Unchanged"
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_value_label: Option<String>,
    pub incoming_value: String,
    pub incoming_value_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NipDiffResult {
    pub target_exe: String,
    pub profile_name: String,
    pub current_source: String,
    pub items: Vec<NipDiffItem>,
    pub added_count: usize,
    pub modified_count: usize,
    pub unchanged_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub file_name: String,
    pub backup_path: String,
    pub target_label: String,
    pub created_at: String,
    pub size_bytes: u64,
    pub setting_count: usize,
}

/// Built-in lookup map of verified NVIDIA DRS Setting IDs -> human-readable titles.
pub fn lookup_drs_setting_name(setting_id: u32) -> Option<&'static str> {
    match setting_id {
        0x0005_F543 => Some("Ultra Low Latency (Low Latency Mode)"),
        0x1083_5002 => Some("Frame Rate Limiter V3"),
        0x00A8_79CF => Some("Vertical Sync"),
        0x005A_375C => Some("Vertical Sync - Tear Control"),
        0x1194_F158 => Some("G-SYNC - Application Mode"),
        0x10A8_79CF => Some("G-SYNC - Application State"),
        0x007B_A09E => Some("Maximum Pre-Rendered Frames"),
        0x20FD_D1F9 => Some("Triple Buffering (OpenGL)"),
        0xB0D3_84C0 => Some("NVIDIA Smooth Motion"),
        0xB0CC_0875 => Some("Smooth Motion - Enabled APIs"),
        0x104D_6667 => Some("DLSS-MFG - Fixed Frame Generation Count"),
        0x1030_8298 => Some("DLSS-MFG - Frame Generation Mode"),
        0x1056_2D0F => Some("DLSS-MFG - Dynamic Frame Generation Count"),
        0x10CF_4125 => Some("DLSS-MFG - Dynamic Target FPS"),
        0x10E4_1E01 => Some("NGX - DLSS-SR Override"),
        0x10E4_1E02 => Some("NGX - DLSS-RR Override"),
        0x10E4_1E03 => Some("NGX - DLSS-FG Override"),
        0x10E4_1E04 => Some("NGX - DLSS-NR DLL Override"),
        0x10E4_1E05 => Some("NGX - DLSS-NR Streamline Override"),
        0x10E4_1DF1 => Some("NGX - DLSS-FG Forced Preset"),
        0x10E4_1DF3 => Some("NGX - DLSS-SR Forced Render Preset"),
        0x10E4_1DF4 => Some("NGX - DLSS-SR Force DLAA"),
        0x10E4_1DF5 => Some("NGX - DLSS-SR Forced Scaling Ratio"),
        0x10E4_1DF7 => Some("NGX - DLSS-RR Forced Ray Reconstruction Preset"),
        0x10E4_1DF8 => Some("NGX - DLSS-NR Forced Preset"),
        0x10AF_B768 => Some("NGX - DLSS-SR Forced Quality"),
        0x0063_4291 => Some("NGX - Model Preset Profile"),
        0x00D5_6821 => Some("DSR / DLDSR - Resolution Factors"),
        0x0011_79F1 => Some("DSR - Smoothness"),
        0x0064_B541 => Some("Preferred Refresh Rate"),
        0x00DD_48FB => Some("RTX HDR - Enable"),
        0x0043_2F84 => Some("RTX HDR - Driver Flags"),
        0x20D6_90F8 => Some("Vulkan/OpenGL Present Method"),
        0x107E_FC5B => Some("Antialiasing - Mode"),
        0x10D7_73D2 => Some("Antialiasing - Setting"),
        0x00D5_5F7D => Some("Antialiasing Compatibility (DX9)"),
        0x00E3_2F8A => Some("Antialiasing Compatibility (DX1x)"),
        0x10D4_8A85 => Some("Antialiasing - Transparency Supersampling"),
        0x0098_C1AC => Some("Multi-Frame Sampled AA (MFAA)"),
        0x1074_C972 => Some("Enable FXAA"),
        0x10D2_BB16 => Some("Anisotropic Filtering Mode"),
        0x101E_61A9 => Some("Anisotropic Filtering Setting"),
        0x00CE_2691 => Some("Texture Filtering - Quality"),
        0x0073_8E8F => Some("Texture Filtering - LOD Bias (DX)"),
        0x0019_BB68 => Some("Texture Filtering - Negative LOD Bias"),
        0x00E7_3211 => Some("Texture Filtering - Anisotropic Sample Optimization"),
        0x002E_CAF2 => Some("Texture Filtering - Trilinear Optimization"),
        0x1057_EB71 => Some("Power Management Mode"),
        0x00AC_8497 => Some("Shader Cache Size"),
        0x20C1_221E => Some("Threaded Optimization"),
        0x000F_00BA => Some("rBAR - Feature"),
        0x000F_00BB => Some("rBAR - Options"),
        0x000F_00FF => Some("rBAR - Size Limit"),
        0x5016_6C5E => Some("CUDA - Force P2 State"),
        _ => None,
    }
}

pub fn format_drs_value_label(setting_id: u32, raw_value: &str) -> String {
    let Some(num) = parse_u32_flexible(raw_value) else {
        return raw_value.trim().to_string();
    };

    match setting_id {
        0x0005_F543 => match num {
            0 => "Off (0x0)".to_string(),
            1 => "On (0x1)".to_string(),
            2 => "Ultra (0x2)".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x1083_5002 => {
            if num == 0 {
                "Off / Unlimited (0x0)".to_string()
            } else {
                format!("{num} FPS (0x{num:08X})")
            }
        }
        0x00A8_79CF => match num {
            0x6092_5292 => "Use 3D Application Setting".to_string(),
            0x0841_6747 => "Force Off".to_string(),
            0x4781_4940 => "Force On".to_string(),
            0x1888_8888 => "Fast Sync".to_string(),
            0x3261_0244 => "1/2 Refresh Rate".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x005A_375C => match num {
            0x9686_1077 => "Standard".to_string(),
            0x9994_1284 => "Adaptive".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x1194_F158 => match num {
            0 => "Off".to_string(),
            1 => "Fullscreen Only".to_string(),
            2 => "Fullscreen + Windowed".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x10A8_79CF => match num {
            0 => "Allow".to_string(),
            1 => "Force Off".to_string(),
            2 => "Disallow".to_string(),
            3 => "ULMB".to_string(),
            4 => "Fixed Refresh Rate".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x101E_61A9 => match num {
            0 => "Application-Controlled".to_string(),
            4 | 8 | 16 => format!("{num}x Anisotropic"),
            _ => format!("{num}x (0x{num:08X})"),
        },
        0x10D2_BB16 => match num {
            0 => "Application-Controlled".to_string(),
            1 => "User-Defined / Off".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x0073_8E8F => match num {
            0xFFFF_FFF4 => "-1.5000 (0xFFFFFFF4)".to_string(),
            0xFFFF_FFF8 => "-1.0000 (0xFFFFFFF8)".to_string(),
            0xFFFF_FFFC => "-0.5000 (0xFFFFFFFC)".to_string(),
            0x0000_0000 => "+0.0000 (Default)".to_string(),
            0x0000_0004 => "+0.5000 (0x00000004)".to_string(),
            _ => {
                let signed = num as i32;
                let bias = (signed as f64) / 8.0;
                format!("{bias:+.4} (0x{num:08X})")
            }
        },
        0x0019_BB68 => match num {
            0 => "Allow (0x0)".to_string(),
            1 => "Clamp (0x1)".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x00AC_8497 => match num {
            0x0000_0000 => "Disabled".to_string(),
            0x0000_1000 => "Driver Default (4 GB)".to_string(),
            0x0000_2800 => "10 GB (0x00002800)".to_string(),
            0x0001_9000 => "100 GB (0x00019000)".to_string(),
            0xFFFF_FFFF => "Unlimited (0xFFFFFFFF)".to_string(),
            _ => format!("{} MB (0x{num:08X})", num),
        },
        0x1057_EB71 => match num {
            0 => "Normal (0x0)".to_string(),
            1 => "Prefer Maximum Performance (0x1)".to_string(),
            5 => "Adaptive (0x5)".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x20C1_221E => match num {
            0 => "Auto".to_string(),
            1 => "On".to_string(),
            2 => "Off".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x20D6_90F8 => match num {
            0 => "Prefer Native".to_string(),
            1 => "Prefer Layered on DXGI Swapchain".to_string(),
            2 => "Auto".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x000F_00BA => match num {
            0 => "Disabled (0x0)".to_string(),
            1 => "Enabled (0x1)".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x000F_00BB => match num {
            0 => "Default (0x0)".to_string(),
            1 => "Enabled — Standard (0x1)".to_string(),
            0x0001_0000 => "Enabled — Heavy Streaming (0x10000)".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x000F_00FF => match num {
            0 => "Driver Default".to_string(),
            0x4000_0000 => "1.0 GB Cap (0x40000000)".to_string(),
            0x8000_0000 => "2.0 GB Cap (0x80000000)".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x10E4_1E01 | 0x10E4_1E02 | 0x10E4_1E03 | 0x10E4_1E04 | 0x10E4_1E05 => match num {
            0 => "Application-Controlled".to_string(),
            1 => "Force Latest Driver NGX Override".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x10E4_1DF3 => match num {
            0 => "Default".to_string(),
            3 => "Preset C (CNN)".to_string(),
            5 => "Preset E (CNN)".to_string(),
            6 => "Preset F (DLAA CNN)".to_string(),
            10 => "Preset J (Transformer Gen-1)".to_string(),
            11 => "Preset K (Latest Transformer)".to_string(),
            _ => format!("Preset 0x{num:02X}"),
        },
        0x104D_6667 => match num {
            0 => "N/A".to_string(),
            1 => "2x Frame Gen".to_string(),
            2 => "3x Frame Gen".to_string(),
            3 => "4x Frame Gen".to_string(),
            4 => "5x Frame Gen".to_string(),
            5 => "6x Frame Gen".to_string(),
            _ => format!("{num} (0x{num:08X})"),
        },
        0x1030_8298 => match num {
            0 => "N/A".to_string(),
            2 => "Fixed Multiplier".to_string(),
            4 => "Dynamic Target FPS".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0xB0D3_84C0 => match num {
            0 => "Off".to_string(),
            1 => "On (Driver Smooth Motion)".to_string(),
            _ => format!("0x{num:08X}"),
        },
        0x0043_2F84 => match num {
            0x00 => "Off".to_string(),
            0x06 => "On — No Deband".to_string(),
            0x0A => "On — Medium Deband".to_string(),
            0x02 => "On — Very High Deband".to_string(),
            _ => format!("0x{num:08X}"),
        },
        _ => format!("0x{num:08X} ({num})"),
    }
}

pub fn parse_u32_flexible(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex.trim(), 16).ok();
    }
    if let Ok(v) = trimmed.parse::<u32>() {
        return Some(v);
    }
    if let Ok(signed) = trimmed.parse::<i32>() {
        return Some(signed as u32);
    }
    None
}

pub fn parse_u64_flexible(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u64::from_str_radix(hex.trim(), 16).ok();
    }
    if let Ok(v) = trimmed.parse::<u64>() {
        return Some(v);
    }
    if let Ok(signed) = trimmed.parse::<i64>() {
        return Some(signed as u64);
    }
    None
}

fn canonicalize_value_type(raw_type: &str) -> String {
    match raw_type.trim().to_ascii_lowercase().as_str() {
        "qword" => "Qword".to_string(),
        "string" | "wstring" => "String".to_string(),
        "ansistring" => "AnsiString".to_string(),
        "binary" => "Binary".to_string(),
        // Legacy "Bitmask" is invalid in NVIDIA Profile Inspector XML; emit valid Dword.
        _ => "Dword".to_string(),
    }
}

fn normalize_setting_value_for_type(value_type: &str, raw: &str) -> String {
    match value_type.trim().to_ascii_lowercase().as_str() {
        "qword" => parse_u64_flexible(raw)
            .map(|v| v.to_string())
            .unwrap_or_else(|| raw.trim().to_string()),
        "string" | "wstring" | "ansistring" | "binary" => raw.trim().to_string(),
        _ => parse_u32_flexible(raw)
            .map(|v| v.to_string())
            .unwrap_or_else(|| raw.trim().to_string()),
    }
}

/// Decodes UTF-8 or UTF-16LE/BE `.nip` XML bytes safely into a UTF-8 `String`.
pub fn decode_xml_bytes(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&u16s)
            .map_err(|e| format!("Invalid UTF-16LE .nip XML encoding: {e}"));
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&u16s)
            .map_err(|e| format!("Invalid UTF-16BE .nip XML encoding: {e}"));
    }
    let stripped = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8(stripped.to_vec())
        .map_err(|e| format!("Invalid UTF-8 .nip XML encoding: {e}"))
}

/// Parses standard NVIDIA Profile Inspector `.nip` XML (`<ArrayOfProfile>` -> `<Profile>`) using `quick-xml`.
pub fn parse_nip_xml(xml: &str) -> Result<Vec<NipProfile>, String> {
    let trimmed = xml.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("Empty .nip XML content.".to_string());
    }

    let mut reader = Reader::from_str(trimmed);
    let mut profiles: Vec<NipProfile> = Vec::new();

    let mut in_profile = false;
    let mut in_executables = false;
    let mut in_setting = false;
    let mut current_tag = String::new();
    let mut current_text = String::new();

    let mut cur_profile = NipProfile {
        profile_name: String::new(),
        executables: Vec::new(),
        settings: Vec::new(),
    };

    let mut cur_name_info = String::new();
    let mut cur_id_str = String::new();
    let mut cur_value_str = String::new();
    let mut cur_value_type = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "Profile" => {
                        in_profile = true;
                        in_executables = false;
                        in_setting = false;
                        cur_profile = NipProfile {
                            profile_name: String::new(),
                            executables: Vec::new(),
                            settings: Vec::new(),
                        };
                    }
                    "Executeables" | "Executables" if in_profile => {
                        in_executables = true;
                    }
                    "ProfileSetting" if in_profile => {
                        in_setting = true;
                        cur_name_info.clear();
                        cur_id_str.clear();
                        cur_value_str.clear();
                        cur_value_type.clear();
                    }
                    _ => {}
                }
                current_tag = tag;
                current_text.clear();
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "Profile" && in_profile {
                    // Nothing inside an empty <Profile />
                } else if (tag == "Executeables" || tag == "Executables") && in_profile {
                    in_executables = false;
                } else if tag == "ProfileSetting" && in_setting {
                    in_setting = false;
                }
                current_tag.clear();
                current_text.clear();
            }
            Ok(Event::Text(e)) => {
                let decoded = e
                    .unescape()
                    .map(|c| c.into_owned())
                    .unwrap_or_else(|_| String::from_utf8_lossy(e.as_ref()).into_owned());
                current_text.push_str(&decoded);
            }
            Ok(Event::CData(e)) => {
                let decoded = String::from_utf8_lossy(e.as_ref());
                current_text.push_str(&decoded);
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let val_trimmed = current_text.trim();
                if !val_trimmed.is_empty() && tag == current_tag {
                    if in_setting {
                        match tag.as_str() {
                            "SettingNameInfo" => cur_name_info.push_str(val_trimmed),
                            "SettingID" => cur_id_str.push_str(val_trimmed),
                            "SettingValue" => cur_value_str.push_str(val_trimmed),
                            "ValueType" => cur_value_type.push_str(val_trimmed),
                            _ => {}
                        }
                    } else if in_executables && tag == "string" {
                        cur_profile.executables.push(val_trimmed.to_string());
                    } else if in_profile && tag == "ProfileName" {
                        cur_profile.profile_name.push_str(val_trimmed);
                    }
                }
                match tag.as_str() {
                    "Executeables" | "Executables" => {
                        in_executables = false;
                    }
                    "ProfileSetting" if in_setting => {
                        in_setting = false;
                        if let Some(setting_id) = parse_u32_flexible(&cur_id_str) {
                            let setting_id_hex = format!("0x{setting_id:08X}");
                            let name_info = if !cur_name_info.is_empty() {
                                cur_name_info.clone()
                            } else if let Some(known) = lookup_drs_setting_name(setting_id) {
                                known.to_string()
                            } else {
                                format!("DRS Setting ({setting_id_hex})")
                            };
                            let val_type = if cur_value_type.is_empty() {
                                "Dword".to_string()
                            } else {
                                canonicalize_value_type(&cur_value_type)
                            };
                            cur_profile.settings.push(NipProfileSetting {
                                setting_name_info: name_info,
                                setting_id,
                                setting_id_hex,
                                setting_value: normalize_setting_value_for_type(
                                    &val_type,
                                    &cur_value_str,
                                ),
                                value_type: val_type,
                            });
                        }
                    }
                    "Profile" if in_profile => {
                        in_profile = false;
                        if cur_profile.profile_name.is_empty() {
                            cur_profile.profile_name = "Unnamed Profile".to_string();
                        }
                        profiles.push(cur_profile.clone());
                    }
                    _ => {}
                }
                current_tag.clear();
                current_text.clear();
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(format!(
                    "Failed parsing .nip XML at byte {}: {e}",
                    reader.error_position()
                ));
            }
            _ => {}
        }
    }

    if profiles.is_empty() {
        return Err("No valid <Profile> elements were found in the .nip XML.".to_string());
    }

    Ok(profiles)
}

/// Serializes a `NipProfile` into standard Orbmu2k `.nip` XML (UTF-8 encoded) using `quick-xml`.
pub fn serialize_nip_profile(profile: &NipProfile) -> Result<String, String> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);

    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))
        .map_err(|e| format!("XML write error: {e}"))?;

    writer
        .write_event(Event::Start(BytesStart::new("ArrayOfProfile")))
        .map_err(|e| format!("XML write error: {e}"))?;
    writer
        .write_event(Event::Start(BytesStart::new("Profile")))
        .map_err(|e| format!("XML write error: {e}"))?;

    write_text_element(&mut writer, "ProfileName", &profile.profile_name)?;

    writer
        .write_event(Event::Start(BytesStart::new("Executeables")))
        .map_err(|e| format!("XML write error: {e}"))?;
    for exe in &profile.executables {
        let trimmed = exe.trim();
        if !trimmed.is_empty() {
            write_text_element(&mut writer, "string", trimmed)?;
        }
    }
    writer
        .write_event(Event::End(BytesEnd::new("Executeables")))
        .map_err(|e| format!("XML write error: {e}"))?;

    writer
        .write_event(Event::Start(BytesStart::new("Settings")))
        .map_err(|e| format!("XML write error: {e}"))?;

    for s in &profile.settings {
        writer
            .write_event(Event::Start(BytesStart::new("ProfileSetting")))
            .map_err(|e| format!("XML write error: {e}"))?;
        let name_info = if s.setting_name_info.trim().is_empty() {
            lookup_drs_setting_name(s.setting_id)
                .map(String::from)
                .unwrap_or_else(|| format!("DRS Setting (0x{:08X})", s.setting_id))
        } else {
            s.setting_name_info.clone()
        };
        let val_type = canonicalize_value_type(&s.value_type);
        write_text_element(&mut writer, "SettingNameInfo", &name_info)?;
        write_text_element(&mut writer, "SettingID", &s.setting_id.to_string())?;
        write_text_element(
            &mut writer,
            "SettingValue",
            &normalize_setting_value_for_type(&val_type, &s.setting_value),
        )?;
        write_text_element(&mut writer, "ValueType", &val_type)?;
        writer
            .write_event(Event::End(BytesEnd::new("ProfileSetting")))
            .map_err(|e| format!("XML write error: {e}"))?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("Settings")))
        .map_err(|e| format!("XML write error: {e}"))?;
    writer
        .write_event(Event::End(BytesEnd::new("Profile")))
        .map_err(|e| format!("XML write error: {e}"))?;
    writer
        .write_event(Event::End(BytesEnd::new("ArrayOfProfile")))
        .map_err(|e| format!("XML write error: {e}"))?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|e| format!("UTF-8 serialization error: {e}"))
}

fn write_text_element<W: std::io::Write>(
    writer: &mut Writer<W>,
    tag: &str,
    value: &str,
) -> Result<(), String> {
    writer
        .write_event(Event::Start(BytesStart::new(tag)))
        .map_err(|e| format!("XML write error: {e}"))?;
    writer
        .write_event(Event::Text(BytesText::new(value)))
        .map_err(|e| format!("XML write error: {e}"))?;
    writer
        .write_event(Event::End(BytesEnd::new(tag)))
        .map_err(|e| format!("XML write error: {e}"))?;
    Ok(())
}

fn is_global_target(target_exe: &str) -> bool {
    let lower = target_exe.trim().to_lowercase();
    lower.is_empty() || lower == "global" || lower.contains("base profile")
}

fn match_profile_for_target<'a>(profiles: &'a [NipProfile], target_exe: &str) -> Option<&'a NipProfile> {
    if is_global_target(target_exe) {
        return profiles
            .iter()
            .find(|p| {
                let n = p.profile_name.to_lowercase();
                p.executables.is_empty() || n.contains("base profile") || n.contains("global")
            })
            .or_else(|| profiles.first());
    }

    let needle = Path::new(target_exe.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(target_exe.trim())
        .to_lowercase();
    profiles.iter().find(|p| {
        p.executables.iter().any(|e| {
            let el = e.trim().to_lowercase();
            el == needle || el.ends_with(&format!("\\{needle}")) || el.ends_with(&format!("/{needle}"))
        })
    })
}

fn empty_baseline_profile(target_exe: &str) -> NipProfile {
    let is_global = is_global_target(target_exe);
    NipProfile {
        profile_name: if is_global {
            "Base Profile".to_string()
        } else {
            target_exe.trim().to_string()
        },
        executables: if is_global {
            Vec::new()
        } else {
            vec![target_exe.trim().to_lowercase()]
        },
        settings: Vec::new(),
    }
}

/// Reads the current active DRS profile for `target_exe` directly via NVAPI DRS (`nvapi64.dll`),
/// falling back to `nvidiaProfileInspector.exe` custom export or local saved `.nip` files.
/// Never falls back to Global Base Profile when inspecting a per-game executable target.
fn load_current_active_profile(paths: &AppPaths, target_exe: &str) -> (NipProfile, String) {
    let is_global = is_global_target(target_exe);

    // 1. Direct native NVAPI DRS query
    match read_profile_via_nvapi(
        None,
        if is_global { None } else { Some(target_exe) },
        is_global,
    ) {
        Ok(Some(prof)) => return (prof, "Live NVIDIA NVAPI DRS Store".to_string()),
        Ok(None) => {
            return (
                empty_baseline_profile(target_exe),
                "NVIDIA Driver Store (No Active Profile Overrides)".to_string(),
            );
        }
        Err(_) => {}
    }

    // 2. Fallback: nvidiaProfileInspector.exe -exportCustomized
    let temp_export = std::env::temp_dir().join(format!(
        "ngx_inspector_export_{}_{}.nip",
        std::process::id(),
        unix_timestamp_secs()
    ));

    if let Ok(true) = export_customized_profiles_to_temp(paths, &temp_export) {
        if let Ok(raw_bytes) = fs::read(&temp_export) {
            let _ = fs::remove_file(&temp_export);
            if let Ok(xml_str) = decode_xml_bytes(&raw_bytes) {
                if let Ok(exported) = parse_nip_xml(&xml_str) {
                    if let Some(matched) = match_profile_for_target(&exported, target_exe) {
                        return (
                            matched.clone(),
                            "Live NVIDIA DRS Driver Export".to_string(),
                        );
                    }
                    // Per-game targets must never compare against Global Base Profile
                    return (
                        empty_baseline_profile(target_exe),
                        "NVIDIA Driver Export (No Game-Specific Overrides)".to_string(),
                    );
                }
            }
        } else {
            let _ = fs::remove_file(&temp_export);
        }
    }

    // 3. Fallback: locally persisted profiles_dir for matching saved profile
    if let Ok(entries) = fs::read_dir(&paths.profiles_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) != Some("nip") {
                continue;
            }
            if let Ok(raw_bytes) = fs::read(&p) {
                if let Ok(xml_str) = decode_xml_bytes(&raw_bytes) {
                    if let Ok(saved_profiles) = parse_nip_xml(&xml_str) {
                        if let Some(matched) = match_profile_for_target(&saved_profiles, target_exe)
                        {
                            return (
                                matched.clone(),
                                format!(
                                    "Local Profile Cache ({})",
                                    p.file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("saved.nip")
                                ),
                            );
                        }
                    }
                }
            }
        }
    }

    (
        empty_baseline_profile(target_exe),
        "NVIDIA Driver Defaults (No Active Overrides)".to_string(),
    )
}

pub fn compute_nip_diff(
    target_exe: &str,
    current_profile: &NipProfile,
    current_source: String,
    incoming_profile: &NipProfile,
) -> NipDiffResult {
    let mut current_map: HashMap<u32, &NipProfileSetting> = HashMap::new();
    for s in &current_profile.settings {
        current_map.insert(s.setting_id, s);
    }

    let mut items = Vec::new();
    let mut added_count = 0usize;
    let mut modified_count = 0usize;
    let mut unchanged_count = 0usize;

    for inc in &incoming_profile.settings {
        let setting_name = lookup_drs_setting_name(inc.setting_id)
            .map(String::from)
            .unwrap_or_else(|| {
                if !inc.setting_name_info.trim().is_empty() {
                    inc.setting_name_info.clone()
                } else {
                    format!("DRS Setting ({})", inc.setting_id_hex)
                }
            });
        let val_type = canonicalize_value_type(&inc.value_type);
        let inc_norm = normalize_setting_value_for_type(&val_type, &inc.setting_value);
        let inc_label = format_drs_value_label(inc.setting_id, &inc_norm);

        if let Some(cur) = current_map.get(&inc.setting_id) {
            let cur_norm = normalize_setting_value_for_type(&val_type, &cur.setting_value);
            let cur_label = format_drs_value_label(cur.setting_id, &cur_norm);
            let status = if cur_norm == inc_norm {
                unchanged_count += 1;
                "Unchanged".to_string()
            } else {
                modified_count += 1;
                "Modified".to_string()
            };
            items.push(NipDiffItem {
                setting_id: inc.setting_id,
                setting_id_hex: inc.setting_id_hex.clone(),
                setting_name,
                value_type: val_type,
                status,
                current_value: Some(cur_norm),
                current_value_label: Some(cur_label),
                incoming_value: inc_norm,
                incoming_value_label: inc_label,
            });
        } else {
            added_count += 1;
            items.push(NipDiffItem {
                setting_id: inc.setting_id,
                setting_id_hex: inc.setting_id_hex.clone(),
                setting_name,
                value_type: val_type,
                status: "Added".to_string(),
                current_value: None,
                current_value_label: None,
                incoming_value: inc_norm,
                incoming_value_label: inc_label,
            });
        }
    }

    NipDiffResult {
        target_exe: target_exe.trim().to_string(),
        profile_name: incoming_profile.profile_name.clone(),
        current_source,
        items,
        added_count,
        modified_count,
        unchanged_count,
    }
}

/// Command handler: parses incoming `.nip` XML and compares against current active profile for `target_exe`.
pub fn preview_nip_diff(
    paths: &AppPaths,
    target_exe: &str,
    incoming_nip_xml: &str,
) -> Result<NipDiffResult, String> {
    let incoming_profiles = parse_nip_xml(incoming_nip_xml)?;
    let incoming = match_profile_for_target(&incoming_profiles, target_exe)
        .or_else(|| incoming_profiles.first())
        .ok_or_else(|| "Incoming .nip XML did not contain a valid profile.".to_string())?;

    let (current_profile, current_source) = load_current_active_profile(paths, target_exe);
    Ok(compute_nip_diff(
        target_exe,
        &current_profile,
        current_source,
        incoming,
    ))
}

pub fn profile_backups_dir(paths: &AppPaths) -> PathBuf {
    paths.backups_dir.join("profiles")
}

fn prune_old_backups_for_slug(backups_dir: &Path, target_slug: &str, keep: usize) {
    let prefix = format!("{target_slug}_");
    let Ok(read_dir) = fs::read_dir(backups_dir) else {
        return;
    };
    let mut matching: Vec<(SystemTime, PathBuf)> = read_dir
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let name = p.file_name()?.to_str()?;
            if !name.starts_with(&prefix) || !name.to_ascii_lowercase().ends_with(".nip") {
                return None;
            }
            let mtime = fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            Some((mtime, p))
        })
        .collect();

    if matching.len() <= keep {
        return;
    }
    matching.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old_path) in matching.into_iter().skip(keep) {
        let _ = fs::remove_file(old_path);
    }
}

/// Prepares the mandatory timestamped rollback backup in `backups/profiles/` and produces
/// the selectively merged `.nip` XML ready to apply via NVAPI DRS or NVIDIA Profile Inspector.
pub fn prepare_backup_and_merged_nip(
    paths: &AppPaths,
    target_exe: &str,
    incoming_nip_xml: &str,
    selected_setting_ids: Option<Vec<u32>>,
) -> Result<(String, String, String, usize), String> {
    let incoming_profiles = parse_nip_xml(incoming_nip_xml)?;
    let incoming = match_profile_for_target(&incoming_profiles, target_exe)
        .or_else(|| incoming_profiles.first())
        .ok_or_else(|| "Incoming .nip XML did not contain a valid profile.".to_string())?;

    let (current_profile, _source) = load_current_active_profile(paths, target_exe);

    // 1. Always create a unique, collision-proof rollback backup BEFORE modifying driver settings
    let backups_dir = profile_backups_dir(paths);
    fs::create_dir_all(&backups_dir)
        .map_err(|e| format!("Failed creating backups/profiles directory: {e}"))?;

    let target_slug = {
        let s = slugify(if is_global_target(target_exe) {
            "global_base_profile"
        } else {
            target_exe
        });
        if s.is_empty() {
            "profile".to_string()
        } else {
            s
        }
    };
    let (secs, millis) = unix_timestamp_secs_and_millis();
    let ts_label = format_utc_filename_timestamp(secs);
    let mut backup_file_name = format!("{target_slug}_{ts_label}_{millis:03}.nip");
    let mut backup_path = backups_dir.join(&backup_file_name);
    let mut suffix = 1u32;
    while backup_path.exists() {
        backup_file_name = format!("{target_slug}_{ts_label}_{millis:03}_{suffix}.nip");
        backup_path = backups_dir.join(&backup_file_name);
        suffix += 1;
    }

    let backup_xml = serialize_nip_profile(&current_profile)?;
    fs::write(&backup_path, &backup_xml).map_err(|e| {
        format!(
            "Failed writing mandatory rollback backup {}: {e}",
            backup_path.display()
        )
    })?;
    prune_old_backups_for_slug(&backups_dir, &target_slug, MAX_BACKUPS_PER_PROFILE);

    // 2. Merge selected incoming settings onto current profile
    let selected_set: Option<HashSet<u32>> =
        selected_setting_ids.map(|ids| ids.into_iter().collect());

    let mut merged_settings = current_profile.settings.clone();
    let mut applied_count = 0usize;

    for inc in &incoming.settings {
        if let Some(ref allow) = selected_set {
            if !allow.contains(&inc.setting_id) {
                continue;
            }
        }
        applied_count += 1;
        if let Some(existing) = merged_settings
            .iter_mut()
            .find(|s| s.setting_id == inc.setting_id)
        {
            *existing = inc.clone();
        } else {
            merged_settings.push(inc.clone());
        }
    }

    if applied_count == 0 {
        return Err("No settings were selected to apply.".to_string());
    }

    let final_executables = if is_global_target(target_exe) {
        Vec::new()
    } else {
        let mut seen = HashSet::new();
        let mut exes = Vec::new();
        for candidate in current_profile
            .executables
            .iter()
            .chain(incoming.executables.iter())
            .map(String::as_str)
            .chain(std::iter::once(target_exe.trim()))
        {
            let trimmed = candidate.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            if seen.insert(lower.clone()) {
                exes.push(lower);
            }
        }
        exes
    };

    let final_profile = NipProfile {
        profile_name: if is_global_target(target_exe) {
            "Base Profile".to_string()
        } else if !incoming.profile_name.trim().is_empty() {
            incoming.profile_name.clone()
        } else {
            target_exe.trim().to_string()
        },
        executables: final_executables,
        settings: merged_settings,
    };

    let final_xml = serialize_nip_profile(&final_profile)?;
    Ok((backup_file_name, target_slug, final_xml, applied_count))
}

/// Command handler: creates a timestamped rollback backup in `backups/profiles/`, selectively merges
/// requested Setting IDs (or all if `None`), and applies via NVAPI DRS or elevated NPI.
pub fn apply_nip_with_backup(
    paths: &AppPaths,
    target_exe: &str,
    incoming_nip_xml: &str,
    selected_setting_ids: Option<Vec<u32>>,
) -> Result<String, String> {
    let (backup_file_name, target_slug, final_xml, applied_count) =
        prepare_backup_and_merged_nip(paths, target_exe, incoming_nip_xml, selected_setting_ids)?;
    let apply_result = apply_nip_profile_to_driver(paths, &target_slug, &final_xml)?;
    if !apply_result.applied_to_driver {
        return Err(format!(
            "Saved rollback backup ({backup_file_name}), but driver changes were NOT applied: {}",
            apply_result.message
        ));
    }

    Ok(format!(
        "Saved rollback backup ({backup_file_name}) and merged {applied_count} setting(s). {}",
        apply_result.message
    ))
}

/// Lists all timestamped `.nip` rollback backups stored in `backups/profiles/`, newest first.
pub fn list_profile_backups(paths: &AppPaths) -> Result<Vec<BackupEntry>, String> {
    let backups_dir = profile_backups_dir(paths);
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }

    let mut entries_with_mtime: Vec<(u128, BackupEntry)> = Vec::new();
    let read_dir = fs::read_dir(&backups_dir)
        .map_err(|e| format!("Failed reading profile backups directory: {e}"))?;

    for entry in read_dir.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if p.extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("nip"))
            != Some(true)
        {
            continue;
        }
        let file_name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("backup.nip")
            .to_string();
        let meta = fs::metadata(&p).ok();
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_nanos = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let modified_secs = (modified_nanos / 1_000_000_000) as u64;

        let (target_label, setting_count) = fs::read(&p)
            .ok()
            .and_then(|b| decode_xml_bytes(&b).ok())
            .and_then(|s| parse_nip_xml(&s).ok())
            .and_then(|profs| profs.into_iter().next())
            .map(|prof| {
                let lbl = prof
                    .executables
                    .first()
                    .cloned()
                    .filter(|e| !e.is_empty())
                    .unwrap_or(prof.profile_name);
                (lbl, prof.settings.len())
            })
            .unwrap_or_else(|| (file_name.clone(), 0));

        entries_with_mtime.push((
            modified_nanos,
            BackupEntry {
                file_name,
                backup_path: p.to_string_lossy().to_string(),
                target_label,
                created_at: format_utc_display_timestamp(modified_secs),
                size_bytes,
                setting_count,
            },
        ));
    }

    entries_with_mtime.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(entries_with_mtime.into_iter().map(|(_, e)| e).collect())
}

fn confine_backup_path(paths: &AppPaths, backup_path: &str) -> Result<PathBuf, String> {
    let backups_dir = profile_backups_dir(paths);
    let canonical_base = fs::canonicalize(&backups_dir)
        .map_err(|_| "Profile backups directory does not exist yet.".to_string())?;
    let canonical_target = fs::canonicalize(Path::new(backup_path.trim()))
        .map_err(|e| format!("Backup file not found: {e}"))?;

    if !canonical_target.starts_with(&canonical_base) {
        return Err(
            "Refused backup operation: file path must reside strictly inside backups/profiles/."
                .to_string(),
        );
    }
    if canonical_target
        .extension()
        .and_then(|s| s.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("nip"))
        != Some(true)
    {
        return Err("Refused backup operation: only .nip backup files are allowed.".to_string());
    }
    Ok(canonical_target)
}

/// Validates that `backup_path` resides strictly inside `backups/profiles/`, ends with `.nip`,
/// and parses cleanly as NVIDIA Profile Inspector XML.
pub fn validate_and_read_backup(
    paths: &AppPaths,
    backup_path: &str,
) -> Result<(String, String), String> {
    let canonical_target = confine_backup_path(paths, backup_path)?;
    let raw_bytes = fs::read(&canonical_target)
        .map_err(|e| format!("Failed reading backup file: {e}"))?;
    let xml = decode_xml_bytes(&raw_bytes)?;
    let parsed = parse_nip_xml(&xml)?;
    let profile_title = parsed
        .first()
        .map(|p| p.profile_name.clone())
        .unwrap_or_else(|| "restored_profile".to_string());
    Ok((profile_title, xml))
}

/// Previews setting differences between the active driver profile and a stored `.nip` backup.
pub fn preview_backup_restore_diff(
    paths: &AppPaths,
    backup_path: &str,
) -> Result<BackupRestoreDiff, String> {
    let (_title, xml) = validate_and_read_backup(paths, backup_path)?;
    let parsed = parse_nip_xml(&xml)?;
    let backup_prof = parsed
        .first()
        .ok_or_else(|| "Backup .nip contains no profile.".to_string())?;
    let target_exe = backup_prof
        .executables
        .first()
        .cloned()
        .unwrap_or_else(|| "Global".to_string());
    let (current_prof, _src) = load_current_active_profile(paths, &target_exe);

    let mut cur_map: HashMap<u32, &NipProfileSetting> = HashMap::new();
    for s in &current_prof.settings {
        cur_map.insert(s.setting_id, s);
    }
    let mut bkp_map: HashMap<u32, &NipProfileSetting> = HashMap::new();
    for s in &backup_prof.settings {
        bkp_map.insert(s.setting_id, s);
    }

    let mut all_ids: Vec<u32> = cur_map
        .keys()
        .chain(bkp_map.keys())
        .copied()
        .collect::<HashSet<u32>>()
        .into_iter()
        .collect();
    all_ids.sort_unstable();

    let mut changes = Vec::new();
    for id in all_ids {
        let cur = cur_map.get(&id).copied();
        let bkp = bkp_map.get(&id).copied();
        let name = lookup_drs_setting_name(id)
            .map(String::from)
            .or_else(|| bkp.map(|s| s.setting_name_info.clone()))
            .or_else(|| cur.map(|s| s.setting_name_info.clone()))
            .unwrap_or_else(|| format!("DRS Setting (0x{id:08X})"));

        match (cur, bkp) {
            (Some(c), Some(b)) => {
                let c_label = format_drs_value_label(id, &c.setting_value);
                let b_label = format_drs_value_label(id, &b.setting_value);
                let change_kind = if c.setting_value == b.setting_value {
                    "unchanged"
                } else {
                    "restore"
                };
                changes.push(BackupRestoreDiffItem {
                    setting_id: format!("0x{id:08X}"),
                    setting_name: name,
                    current_value: Some(c_label),
                    backup_value: Some(b_label),
                    change_kind: change_kind.to_string(),
                });
            }
            (None, Some(b)) => {
                changes.push(BackupRestoreDiffItem {
                    setting_id: format!("0x{id:08X}"),
                    setting_name: name,
                    current_value: None,
                    backup_value: Some(format_drs_value_label(id, &b.setting_value)),
                    change_kind: "restore".to_string(),
                });
            }
            (Some(c), None) => {
                changes.push(BackupRestoreDiffItem {
                    setting_id: format!("0x{id:08X}"),
                    setting_name: name,
                    current_value: Some(format_drs_value_label(id, &c.setting_value)),
                    backup_value: None,
                    change_kind: "remove".to_string(),
                });
            }
            (None, None) => {}
        }
    }

    Ok(BackupRestoreDiff {
        backup_path: backup_path.to_string(),
        profile_name: backup_prof.profile_name.clone(),
        total_backup_settings: backup_prof.settings.len(),
        total_current_settings: current_prof.settings.len(),
        changes,
    })
}

/// Deletes a single backup `.nip` strictly confined inside `backups/profiles/`.
pub fn delete_profile_backup(paths: &AppPaths, backup_path: &str) -> Result<(), String> {
    let target = confine_backup_path(paths, backup_path)?;
    fs::remove_file(&target).map_err(|e| format!("Failed deleting backup file: {e}"))
}

/// Confines `backup_path` strictly inside `backups/profiles/`, verifies it parses cleanly,
/// and applies it back via NVAPI DRS (deleting unlisted post-backup settings) or UAC elevation.
pub fn restore_profile_backup(paths: &AppPaths, backup_path: &str) -> Result<(), String> {
    let (profile_title, xml) = validate_and_read_backup(paths, backup_path)?;
    let res = apply_nip_profile_to_driver_with_mode(paths, &profile_title, &xml, true)?;
    if !res.applied_to_driver {
        return Err(res.message);
    }
    Ok(())
}

fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn unix_timestamp_secs_and_millis() -> (u64, u32) {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    (dur.as_secs(), dur.subsec_millis())
}

/// Converts Unix epoch seconds into (year, month, day, hour, minute, second) in UTC without external crates.
fn civil_from_unix_secs(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = (rem / 3_600) as u32;
    let minute = ((rem % 3_600) / 60) as u32;
    let second = (rem % 60) as u32;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    if m <= 2 {
        y += 1;
    }
    (y, m, d, hour, minute, second)
}

fn format_utc_filename_timestamp(secs: u64) -> String {
    let (y, m, d, hh, mm, ss) = civil_from_unix_secs(secs);
    format!("{y:04}{m:02}{d:02}_{hh:02}{mm:02}{ss:02}")
}

fn format_utc_display_timestamp(secs: u64) -> String {
    let (y, m, d, hh, mm, ss) = civil_from_unix_secs(secs);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_paths(tag: &str) -> AppPaths {
        let root = std::env::temp_dir().join(format!("ngx_nip_test_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = AppPaths {
            is_portable: true,
            data_dir: root.clone(),
            cache_dir: root.join("cache"),
            dlss_cache_dir: root.join("cache").join("dlss"),
            deps_cache_dir: root.join("cache").join("deps"),
            profiles_dir: root.join("profiles"),
            backups_dir: root.join("backups"),
            dlss_swap_backups_dir: root.join("backups").join("dlss_dll_swaps"),
            artwork_dir: root.join("artwork"),
            tools_dir: root.join("tools"),
            state_file: root.join("ngx_state.json"),
        };
        let _ = fs::create_dir_all(&paths.profiles_dir);
        let _ = fs::create_dir_all(&paths.backups_dir);
        paths
    }

    #[test]
    fn parses_standard_nip_xml_and_computes_added_modified_unchanged_diff() {
        let current_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<ArrayOfProfile>
  <Profile>
    <ProfileName>Cyberpunk 2077</ProfileName>
    <Executeables>
      <string>cyberpunk2077.exe</string>
    </Executeables>
    <Settings>
      <ProfileSetting>
        <SettingNameInfo>Ultra Low Latency</SettingNameInfo>
        <SettingID>390467</SettingID>
        <SettingValue>1</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
      <ProfileSetting>
        <SettingNameInfo>Anisotropic Filtering</SettingNameInfo>
        <SettingID>270426537</SettingID>
        <SettingValue>16</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
    </Settings>
  </Profile>
</ArrayOfProfile>"#;

        let incoming_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<ArrayOfProfile>
  <Profile>
    <ProfileName>Cyberpunk 2077 — Low Latency</ProfileName>
    <Executeables>
      <string>cyberpunk2077.exe</string>
      <string>redprelauncher.exe</string>
    </Executeables>
    <Settings>
      <ProfileSetting>
        <SettingNameInfo>Ultra Low Latency</SettingNameInfo>
        <SettingID>0x0005F543</SettingID>
        <SettingValue>2</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
      <ProfileSetting>
        <SettingNameInfo>Anisotropic Filtering</SettingNameInfo>
        <SettingID>0x101E61A9</SettingID>
        <SettingValue>16</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
      <ProfileSetting>
        <SettingNameInfo>Frame Rate Limiter V3</SettingNameInfo>
        <SettingID>0x10835002</SettingID>
        <SettingValue>141</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
    </Settings>
  </Profile>
</ArrayOfProfile>"#;

        let cur = parse_nip_xml(current_xml).unwrap();
        let inc = parse_nip_xml(incoming_xml).unwrap();
        let diff = compute_nip_diff(
            "cyberpunk2077.exe",
            &cur[0],
            "Test Baseline".to_string(),
            &inc[0],
        );

        assert_eq!(diff.added_count, 1);
        assert_eq!(diff.modified_count, 1);
        assert_eq!(diff.unchanged_count, 1);
        assert_eq!(diff.items[0].status, "Modified");
        assert_eq!(diff.items[1].status, "Unchanged");
        assert_eq!(diff.items[2].status, "Added");
        assert!(diff.items[2].incoming_value_label.contains("141 FPS"));
    }

    #[test]
    fn selective_merge_creates_rollback_backup_preserves_multi_exes_and_blocks_traversal() {
        let paths = test_paths("backup_flow");
        let incoming_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<ArrayOfProfile>
  <Profile>
    <ProfileName>Cyberpunk 2077</ProfileName>
    <Executeables>
      <string>cyberpunk2077.exe</string>
      <string>bin\x64\cyberpunk2077.exe</string>
    </Executeables>
    <Settings>
      <ProfileSetting>
        <SettingNameInfo>Ultra Low Latency</SettingNameInfo>
        <SettingID>0x0005F543</SettingID>
        <SettingValue>2</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
      <ProfileSetting>
        <SettingNameInfo>Shader Cache Size</SettingNameInfo>
        <SettingID>0x00AC8497</SettingID>
        <SettingValue>10240</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
    </Settings>
  </Profile>
</ArrayOfProfile>"#;

        let (backup_name, _slug, merged_xml, applied_count) = prepare_backup_and_merged_nip(
            &paths,
            "cyberpunk2077.exe",
            incoming_xml,
            Some(vec![0x0005_F543]),
        )
        .unwrap();
        assert!(backup_name.ends_with(".nip"));
        assert!(merged_xml.contains("encoding=\"utf-8\""));
        assert_eq!(applied_count, 1);

        let merged_profiles = parse_nip_xml(&merged_xml).unwrap();
        assert_eq!(merged_profiles[0].settings.len(), 1);
        assert_eq!(merged_profiles[0].settings[0].setting_id, 0x0005_F543);
        assert_eq!(merged_profiles[0].executables.len(), 2);

        let backups = list_profile_backups(&paths).unwrap();
        assert_eq!(backups.len(), 1);

        let escape_file = paths.data_dir.join("outside.nip");
        fs::write(&escape_file, incoming_xml).unwrap();
        let err = validate_and_read_backup(&paths, &escape_file.to_string_lossy());
        assert!(err.is_err());

        let (_title, restored_xml) = validate_and_read_backup(&paths, &backups[0].backup_path).unwrap();
        assert!(restored_xml.contains("<ArrayOfProfile>"));

        let restore_diff = preview_backup_restore_diff(&paths, &backups[0].backup_path).unwrap();
        assert_eq!(restore_diff.total_backup_settings, 0);

        delete_profile_backup(&paths, &backups[0].backup_path).unwrap();
        assert_eq!(list_profile_backups(&paths).unwrap().len(), 0);

        let _ = fs::remove_dir_all(&paths.data_dir);
    }

    #[test]
    fn parse_nip_handles_empty_tags_and_preserves_string_values() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<ArrayOfProfile>
  <Profile>
    <ProfileName>Test &amp; Custom</ProfileName>
    <Executeables />
    <Settings>
      <ProfileSetting>
        <SettingNameInfo>Custom Tag</SettingNameInfo>
        <SettingID>0x12345678</SettingID>
        <SettingValue>007</SettingValue>
        <ValueType>String</ValueType>
      </ProfileSetting>
      <ProfileSetting>
        <SettingNameInfo>rBAR Feature</SettingNameInfo>
        <SettingID>0x000F00BA</SettingID>
        <SettingValue>1</SettingValue>
        <ValueType>Bitmask</ValueType>
      </ProfileSetting>
    </Settings>
  </Profile>
</ArrayOfProfile>"#;

        let parsed = parse_nip_xml(xml).unwrap();
        assert_eq!(parsed[0].profile_name, "Test & Custom");
        assert_eq!(parsed[0].settings[0].setting_value, "007");
        assert_eq!(parsed[0].settings[1].value_type, "Dword");
    }
}
