# MSIFlow

Linux utility for MSI laptop telemetry, fan curves, battery charge limits, and hardware diagnostic reporting (Rust + Tauri).

![MSIFlow UI](assets/screenshot_en.png)
![MSIFlow UI](assets/screenshot_light.png)
## Highlights
- **Real-time Telemetry:** CPU/GPU temperatures, clock speeds, power draw, VRAM usage, RPM readings, and sparkline history.
- **Hardware Controls (Verified Models):** Draggable CPU/GPU fan curve editor (*Quiet, Balanced, Performance, Gaming*), Cooler Boost toggle, and battery charge limits (`60%`, `80%`, `100%`).
- **Cross-Hardware Support:** Intel/AMD CPU metrics via `/sys` and RAPL; NVIDIA (`nvidia-smi`) and AMD Radeon (`amdgpu` sysfs) GPU fallback.
- **Diagnostic Reporting:** One-click report in **Settings → GitHub'da Raporla** that copies the report to the clipboard and opens the browser via `xdg-open`.

## Verification & Safety
- Write controls are locked to **Stealth 15M A11UEK** (`E1563IMS.11E`); other models run in **read-only safe mode**.
- Read-only `amdgpu` sysfs support has not yet been verified on real AMD hardware.

## Installation
- **Debian / Ubuntu:** `sudo dpkg -i msiflow_*.deb`
- **Fedora / openSUSE:** `sudo rpm -i msiflow-*.rpm`
- **AppImage:** `chmod +x *.AppImage` and run; use **Auto Setup** for persistent `ec_sys` and RAPL permissions.

# MSIFlow

MSI dizüstü bilgisayarlar için telemetri, fan eğrisi, pil şarj limiti ve donanım tanı raporu aracı (Rust + Tauri).

![MSIFlow Arayüzü](assets/screenshot.png)

## Öne Çıkan Özellikler
- **Canlı Telemetri:** CPU/GPU sıcaklıkları, saat hızları, güç tüketimi, VRAM kullanımı, RPM okumaları ve sparkline geçmişi.
- **Donanım Kontrolleri (Doğrulanmış Modeller):** Sürüklenebilir CPU/GPU fan eğrisi düzenleyicisi (*Sessiz, Dengeli, Performans, Oyun*), Cooler Boost anahtarı ve pil şarj limitleri (`%60`, `%80`, `%100`).
- **Çapraz Donanım Desteği:** `/sys` ve RAPL üzerinden Intel/AMD CPU metrikleri; NVIDIA (`nvidia-smi`) ve AMD Radeon (`amdgpu` sysfs) GPU yedeği.
- **Tanı Raporlama:** **Ayarlar → GitHub'da Raporla** üzerinden raporu panoya kopyalayıp `xdg-open` ile tarayıcıda açma.

## Doğrulama ve Güvenlik
- Yazma kontrolleri yalnızca **Stealth 15M A11UEK** (`E1563IMS.11E`) için açıktır; diğer modeller **salt okunur güvenli modda** çalışır.
- Salt okunur `amdgpu` sysfs desteği henüz gerçek AMD donanımda doğrulanmamıştır.

## Kurulum
- **Debian / Ubuntu:** `sudo dpkg -i msiflow_*.deb`
- **Fedora / openSUSE:** `sudo rpm -i msiflow-*.rpm`
- **AppImage:** `chmod +x *.AppImage` ile çalıştır; kalıcı `ec_sys` ve RAPL izinleri için **Otomatik Kurulum** aracını kullan.
