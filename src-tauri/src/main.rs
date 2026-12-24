#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const EC_PATH: &str = "/sys/kernel/debug/ec/ec0/io";
const RAPL_ENERGY_PATH: &str = "/sys/class/powercap/intel-rapl/intel-rapl:0/energy_uj";
const RAPL_MAX_PATH: &str = "/sys/class/powercap/intel-rapl/intel-rapl:0/max_energy_range_uj";

#[derive(Serialize)]
struct DeviceInfo {
    model: String,
    bios: String,
    verified: bool,
    ec_available: bool,
}

#[derive(Serialize)]
struct Telemetry {
    cpu_temp: u8,
    gpu_temp: u8,
    cpu_rpm: u32,
    gpu_rpm: u32,
    cooler_boost: bool,
    battery_limit: u8,
    cpu_clock_ghz: Option<String>,
    cpu_power_w: Option<String>,
    cpu_load_pct: Option<String>,
    gpu_clock_mhz: Option<String>,
    gpu_power_w: Option<String>,
    gpu_vram_gb: Option<String>,
}

#[derive(Default)]
struct MetricState {
    prev_cpu: Option<(u64, u64)>,
    prev_rapl: Option<(u64, Instant)>,
}

fn metric_state() -> &'static Mutex<MetricState> {
    static STATE: OnceLock<Mutex<MetricState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(MetricState::default()))
}

fn read_trimmed(path: &str) -> String {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn read_cpu_clock_ghz() -> Option<String> {
    let mut sum_khz: f64 = 0.0;
    let mut count: usize = 0;

    if let Ok(entries) = fs::read_dir("/sys/devices/system/cpu") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("cpu") && s[3..].chars().all(|c| c.is_ascii_digit()) && s.len() > 3 {
                let p = entry.path().join("cpufreq/scaling_cur_freq");
                if let Ok(val) = fs::read_to_string(p) {
                    if let Ok(khz) = val.trim().parse::<f64>() {
                        sum_khz += khz;
                        count += 1;
                    }
                }
            }
        }
    }

    if count > 0 {
        return Some(format!("{:.2}", (sum_khz / count as f64) / 1_000_000.0));
    }

    if let Ok(info) = fs::read_to_string("/proc/cpuinfo") {
        let mut sum_mhz = 0.0;
        let mut n = 0usize;
        for line in info.lines() {
            if line.starts_with("cpu MHz") {
                if let Some(v) = line.split(':').nth(1) {
                    if let Ok(mhz) = v.trim().parse::<f64>() {
                        sum_mhz += mhz;
                        n += 1;
                    }
                }
            }
        }
        if n > 0 {
            return Some(format!("{:.2}", (sum_mhz / n as f64) / 1000.0));
        }
    }

    None
}

fn read_cpu_load_pct(state: &mut MetricState) -> Option<String> {
    let content = fs::read_to_string("/proc/stat").ok()?;
    let line = content.lines().next()?;
    if !line.starts_with("cpu ") {
        return None;
    }

    let nums: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return None;
    }

    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    let total: u64 = nums.iter().sum();

    let result = if let Some((prev_total, prev_idle)) = state.prev_cpu {
        let dt = total.saturating_sub(prev_total);
        let di = idle.saturating_sub(prev_idle);
        if dt > 0 {
            let used = ((dt.saturating_sub(di)) as f64 / dt as f64) * 100.0;
            Some(format!("{:.0}", used.clamp(0.0, 100.0)))
        } else {
            None
        }
    } else {
        None
    };

    state.prev_cpu = Some((total, idle));
    result
}

fn read_cpu_power_w(state: &mut MetricState) -> Option<String> {
    let energy_str = fs::read_to_string(RAPL_ENERGY_PATH).ok()?;
    let curr_uj = energy_str.trim().parse::<u64>().ok()?;
    let now = Instant::now();

    let result = if let Some((prev_uj, prev_time)) = state.prev_rapl {
        let dt = now.duration_since(prev_time).as_secs_f64();
        if dt > 0.1 {
            let delta_uj = if curr_uj >= prev_uj {
                curr_uj - prev_uj
            } else {
                let max_uj = fs::read_to_string(RAPL_MAX_PATH)
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .unwrap_or(curr_uj);
                max_uj.saturating_sub(prev_uj) + curr_uj
            };
            let watts = (delta_uj as f64 / 1_000_000.0) / dt;
            if watts.is_finite() && watts >= 0.0 && watts < 250.0 {
                Some(format!("{:.1}", watts))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    state.prev_rapl = Some((curr_uj, now));
    result
}

fn read_nvidia_gpu_stats() -> (Option<String>, Option<String>, Option<String>) {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=clocks.current.graphics,power.draw,memory.used",
            "--format=csv,noheader,nounits",
        ])
        .output();

    let Ok(out) = output else {
        return (None, None, None);
    };
    if !out.status.success() {
        return (None, None, None);
    }

    let line = String::from_utf8_lossy(&out.stdout);
    let Some(first) = line.lines().next() else {
        return (None, None, None);
    };
    let parts: Vec<&str> = first.split(',').map(|s| s.trim()).collect();
    if parts.len() < 3 {
        return (None, None, None);
    }

    let clock = parts[0].parse::<f64>().ok().map(|v| format!("{:.0}", v));
    let power = parts[1].parse::<f64>().ok().map(|v| format!("{:.1}", v));
    let vram = parts[2]
        .parse::<f64>()
        .ok()
        .map(|mb| format!("{:.2}", mb / 1024.0));

    (clock, power, vram)
}

fn read_amd_gpu_stats() -> (Option<String>, Option<String>, Option<String>) {
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return (None, None, None);
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if !name_s.starts_with("card") || name_s.contains('-') {
            continue;
        }

        let dev = entry.path().join("device");
        let vendor = fs::read_to_string(dev.join("vendor"))
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        if vendor != "0x1002" {
            continue;
        }

        let vram = fs::read_to_string(dev.join("mem_info_vram_used"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|b| format!("{:.2}", b / (1024.0 * 1024.0 * 1024.0)));

        let mut clock = None;
        let mut power = None;

        if let Ok(hwmons) = fs::read_dir(dev.join("hwmon")) {
            for h in hwmons.flatten() {
                let hp = h.path();
                if clock.is_none() {
                    clock = fs::read_to_string(hp.join("freq1_input"))
                        .ok()
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .map(|hz| format!("{:.0}", hz / 1_000_000.0));
                }
                if power.is_none() {
                    power = fs::read_to_string(hp.join("power1_average"))
                        .or_else(|_| fs::read_to_string(hp.join("power1_input")))
                        .ok()
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .map(|uw| format!("{:.1}", uw / 1_000_000.0));
                }
            }
        }

        if clock.is_some() || power.is_some() || vram.is_some() {
            return (clock, power, vram);
        }
    }

    (None, None, None)
}

fn read_gpu_stats() -> (Option<String>, Option<String>, Option<String>) {
    let nv = read_nvidia_gpu_stats();
    if nv.0.is_some() || nv.1.is_some() || nv.2.is_some() {
        return nv;
    }
    read_amd_gpu_stats()
}

#[tauri::command]
fn get_device_info() -> DeviceInfo {
    let model = read_trimmed("/sys/class/dmi/id/product_name");
    let bios = read_trimmed("/sys/class/dmi/id/bios_version");
    let verified = model == "Stealth 15M A11UEK" && bios == "E1563IMS.11E";
    let ec_available = fs::metadata(EC_PATH).is_ok();

    DeviceInfo {
        model,
        bios,
        verified,
        ec_available,
    }
}

#[tauri::command]
fn enable_ec_sys() -> Result<String, String> {
    let script = r#"
    modprobe ec_sys write_support=1 && \
    echo 'options ec_sys write_support=1' > /etc/modprobe.d/ec_sys.conf && \
    echo 'ec_sys' > /etc/modules-load.d/ec_sys.conf && \
    echo 'ACTION=="add|change", SUBSYSTEM=="powercap", KERNEL=="intel-rapl:0", RUN+="/bin/sh -c '\''chmod a+r /sys/class/powercap/intel-rapl/intel-rapl:0/energy_uj 2>/dev/null || true'\''"' > /etc/udev/rules.d/99-msiflow-rapl.rules && \
    udevadm control --reload-rules 2>/dev/null || true && \
    udevadm trigger --subsystem-match=powercap 2>/dev/null || true && \
    chmod o+rx /sys/kernel/debug /sys/kernel/debug/ec /sys/kernel/debug/ec/ec0 2>/dev/null || true && \
    chmod 666 /sys/kernel/debug/ec/ec0/io && \
    chmod a+r /sys/class/powercap/intel-rapl/intel-rapl:0/energy_uj 2>/dev/null || true
    "#;

    let status = Command::new("pkexec")
        .arg("sh")
        .arg("-c")
        .arg(script)
        .status()
        .map_err(|e| format!("pkexec başlatılamadı: {e}"))?;

    if status.success() {
        Ok("ec_sys ve CPU watt (RAPL) izinleri kalıcı olarak ayarlandı.".into())
    } else {
        Err("İşlem iptal edildi veya yetki alınamadı.".into())
    }
}

fn read_ec_bytes() -> Result<Vec<u8>, String> {
    let mut file = fs::File::open(EC_PATH).map_err(|e| format!("EC okuma hatası: {e}"))?;
    let mut buf = vec![0u8; 256];
    file.read_exact(&mut buf).map_err(|e| format!("EC bayt hatası: {e}"))?;
    Ok(buf)
}

fn write_ec_byte(offset: u64, value: u8) -> Result<(), String> {
    let info = get_device_info();
    if !info.verified {
        return Err("Doğrulanmamış MSI modeli: yazma kilitli.".into());
    }
    let mut file = OpenOptions::new()
        .write(true)
        .open(EC_PATH)
        .map_err(|e| format!("EC yazma hatası (yetki gerekli): {e}"))?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| format!("EC seek hatası: {e}"))?;
    file.write_all(&[value])
        .map_err(|e| format!("EC yazma başarısız: {e}"))?;
    Ok(())
}

#[tauri::command]
fn get_telemetry() -> Result<Telemetry, String> {
    let d = read_ec_bytes()?;
    let cpu_raw = u16::from_be_bytes([d[0xC8], d[0xC9]]) as u32;
    let gpu_raw = u16::from_be_bytes([d[0xCA], d[0xCB]]) as u32;

    let (cpu_load_pct, cpu_power_w) = {
        let mut st = metric_state().lock().unwrap_or_else(|e| e.into_inner());
        (read_cpu_load_pct(&mut st), read_cpu_power_w(&mut st))
    };
    let cpu_clock_ghz = read_cpu_clock_ghz();
    let (gpu_clock_mhz, gpu_power_w, gpu_vram_gb) = read_gpu_stats();

    Ok(Telemetry {
        cpu_temp: d[0x68],
        gpu_temp: d[0x80],
        cpu_rpm: if cpu_raw > 0 { 478000 / cpu_raw } else { 0 },
        gpu_rpm: if gpu_raw > 0 { 478000 / gpu_raw } else { 0 },
        cooler_boost: (d[0x98] & 0x80) != 0,
        battery_limit: d[0xD7].saturating_sub(0x80),
        cpu_clock_ghz,
        cpu_power_w,
        cpu_load_pct,
        gpu_clock_mhz,
        gpu_power_w,
        gpu_vram_gb,
    })
}

#[tauri::command]
fn set_cooler_boost(enable: bool) -> Result<(), String> {
    let d = read_ec_bytes()?;
    let new_val = if enable { d[0x98] | 0x80 } else { d[0x98] & !0x80 };
    write_ec_byte(0x98, new_val)
}

#[tauri::command]
fn set_battery_limit(percent: u8) -> Result<(), String> {
    if ![60, 80, 100].contains(&percent) {
        return Err("Geçersiz pil limiti (60, 80 veya 100 olmalı).".into());
    }
    write_ec_byte(0xD7, 0x80 + percent)
}

#[tauri::command]
fn set_fan_curve(
    cpu_temps: [u8; 6],
    cpu_speeds: [u8; 7],
    gpu_temps: [u8; 6],
    gpu_speeds: [u8; 7],
) -> Result<(), String> {
    let info = get_device_info();
    if !info.verified {
        return Err("Doğrulanmamış MSI modeli: yazma kilitli.".into());
    }
    for (i, v) in cpu_temps.iter().enumerate() {
        write_ec_byte(0x6A + i as u64, *v)?;
    }
    for (i, v) in cpu_speeds.iter().enumerate() {
        write_ec_byte(0x72 + i as u64, *v)?;
    }
    for (i, v) in gpu_temps.iter().enumerate() {
        write_ec_byte(0x82 + i as u64, *v)?;
    }
    for (i, v) in gpu_speeds.iter().enumerate() {
        write_ec_byte(0x8A + i as u64, *v)?;
    }
    Ok(())
}

#[tauri::command]
fn get_diagnostic_report() -> String {
    let info = get_device_info();
    let vendor = read_trimmed("/sys/class/dmi/id/sys_vendor");
    let kernel = read_trimmed("/proc/sys/kernel/osrelease");
    let cpu_clock = read_cpu_clock_ghz().unwrap_or_else(|| "--".into());
    let gpu = read_gpu_stats();
    let rapl_ok = fs::read_to_string(RAPL_ENERGY_PATH).is_ok();

    let os_pretty = fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|content| {
            content
                .lines()
                .find(|l| l.starts_with("PRETTY_NAME="))
                .map(|l| {
                    l.trim_start_matches("PRETTY_NAME=")
                        .trim_matches('"')
                        .to_string()
                })
        })
        .unwrap_or_else(|| "Bilinmiyor".to_string());

    let cpu_info = fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|c| {
            c.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split(':').nth(1))
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_else(|| "Bilinmiyor".to_string());

    let gpu_info = Command::new("lspci")
        .output()
        .ok()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter(|l| l.contains("VGA") || l.contains("3D controller"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "lspci çıktısı alınamadı".to_string());

    let mut drm_info = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let dev = entry.path().join("device");
            let v = read_trimmed(&format!("{}/vendor", dev.display()));
            let mut hwmon_files = Vec::new();
            if let Ok(hwmons) = fs::read_dir(dev.join("hwmon")) {
                for h in hwmons.flatten() {
                    if let Ok(files) = fs::read_dir(h.path()) {
                        for f in files.flatten() {
                            let fnm = f.file_name().to_string_lossy().to_string();
                            if fnm.starts_with("freq")
                                || fnm.starts_with("power")
                                || fnm.starts_with("temp")
                            {
                                hwmon_files.push(fnm);
                            }
                        }
                    }
                }
            }
            hwmon_files.sort();
            drm_info.push(format!("{name} (vendor={v}): {}", hwmon_files.join(", ")));
        }
    }

    format!(
        "### Donanım Bilgileri\n\
         - **Üretici:** {}\n\
         - **Model:** {}\n\
         - **BIOS:** {}\n\
         - **Doğrulanmış Model:** {}\n\
         - **ec_sys Erişimi:** {}\n\
         - **RAPL Okunabilir:** {}\n\n\
         ### Sistem Bilgileri\n\
         - **OS:** {}\n\
         - **Kernel:** {}\n\
         - **CPU:** {}\n\n\
         ### Okunan Sensörler\n\
         - **CPU Saat:** {} GHz\n\
         - **GPU Saat / Güç / VRAM:** {} MHz / {} W / {} GB\n\n\
         ### GPU (lspci)\n```\n{}\n```\n\n\
         ### DRM / hwmon Yapısı\n{}\n\n\
         ### Sorun Açıklaması\n\
         (Hangi değerler `--` görünüyor veya nasıl bir sorun yaşadınız?)",
        vendor,
        info.model,
        info.bios,
        info.verified,
        info.ec_available,
        rapl_ok,
        os_pretty,
        kernel,
        cpu_info,
        cpu_clock,
        gpu.0.unwrap_or_else(|| "--".into()),
        gpu.1.unwrap_or_else(|| "--".into()),
        gpu.2.unwrap_or_else(|| "--".into()),
        gpu_info,
        if drm_info.is_empty() {
            "Bulunamadı".into()
        } else {
            drm_info.join("\n")
        }
    )
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Yalnızca HTTP/HTTPS bağlantıları açılabilir.".into());
    }
    Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("Tarayıcı açılamadı: {e}"))?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_device_info,
            enable_ec_sys,
            get_telemetry,
            set_cooler_boost,
            set_battery_limit,
            set_fan_curve,
            get_diagnostic_report,
            open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("MSIFlow başlatılamadı");
}
