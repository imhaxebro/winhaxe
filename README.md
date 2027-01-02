<div align="center">

<p><img src="assets/logo.svg" alt="WinHAXE" width="110"></p>

# WinHAXE

**100% offline, source-audited, auto-updater-free native Rust desktop suite for Windows 10/11.**

[![Windows 10 | 11](https://img.shields.io/badge/Windows-10_%7C_11_x64-0078D4?style=flat-square&logo=windows11&logoColor=white)](https://github.com/imhaxebro/winhaxe/releases/latest)
[![Rust](https://img.shields.io/badge/made_with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![100% Offline](https://img.shields.io/badge/Network-100%25_Offline_%C2%B7_0_HTTP_DLLs-2ea44f?style=flat-square)](#security--offline-hardening)
[![No Auto-Updater](https://img.shields.io/badge/Auto--Updater-Removed-6f42c1?style=flat-square)](#security--offline-hardening)
[![License: MIT | Apache-2.0](https://img.shields.io/badge/License-MIT_%7C_Apache--2.0-555?style=flat-square)](#credits--license)
[![Release](https://img.shields.io/github/v/release/imhaxebro/winhaxe?style=flat-square&color=7aa2f7)](https://github.com/imhaxebro/winhaxe/releases/latest)

[Screenshots](#screenshots) · [English](#english) · [Türkçe](#türkçe) · [Download `WinHAXE.exe`](https://github.com/imhaxebro/winhaxe/releases/latest)

</div>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="WinHAXE desktop with bottom bar, file explorer and settings" width="100%"></p>

---

<a id="screenshots"></a>
## Screenshots / Ekran Görüntüleri

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="Explorer with tabs, Quick Access and drives"><br><sub><b>Explorer</b> · Tabs, Quick Access &amp; fast native folder views</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="Task Manager Performance view"><br><sub><b>Task Manager</b> · CPU, memory, disks, Ethernet &amp; GPU</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="Settings Display and System overview"><br><sub><b>Settings</b> · Display, sound, power, network &amp; system</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="Personalization page with 13 styles"><br><sub><b>Personalization</b> · 13 styles, custom colors &amp; 15 languages</sub></td>
</tr>
</table>

---

<a id="english"></a>
## English

**WinHAXE** is a 100% offline, locally compiled, and security-hardened native Rust desktop suite for Windows 10/11 (x64). No .NET, no Electron, no background updater, and no outbound HTTP traffic — just fast, reversible Win32 components bundled into one self-contained installer (`WinHAXE.exe`).

<a id="security--offline-hardening"></a>
### Security & Offline Hardening

Every network client, remote downloader, and auto-update task has been stripped at the source level before compiling:

- **Zero HTTP/Network DLL Imports:** `winhttp.dll`, `wininet.dll`, `urlmon.dll`, and `dnsapi.dll` are completely absent from **all 21 / 21** compiled executables (verified via `dumpbin /imports`).
- **No Auto-Updater or SYSTEM Task:** The `WinRust-update` scheduled task is disabled and deleted if present. No background update checks run at boot or hourly.
- **Remote Callers Stubbed Offline:**
  - `common/src/dev_updates/*` — `winhttp` and public HTTP clients replaced with offline stubs.
  - `common/src/mods.rs` & `plugins/topbar/src/shot/upload.rs` — all `curl.exe` download/upload paths removed.
  - `common/src/portal.rs` — `msftconnecttest.com` TCP probes removed.
  - `plugins/rust-settings` — remote wallpaper downloads and `WinInet` imports removed.
  - `plugins/rusty-lyrics` & `plugins/view-bar-spotify` — remote `Web_Http` lyrics/artwork fetches removed.
  - `tools/winrust-dev-dl` — exits immediately in offline mode.
- **Live Runtime Check:** Verified on Windows 11 with **`TCP=0, UDP=0`** open sockets across all running WinHAXE processes.
  *(Note: `Task manager.exe` and `topbar.exe` retain `ws2_32.dll` solely for local `127.0.0.1` loopback ETW self-test and local Wi-Fi adapter reachability checks.)*

### Included Components

| Component | Binary | Description |
| :--- | :--- | :--- |
| **Taskbar** | `topbar.exe` / `reshell.exe` | Lightweight Windows 11-style bottom bar, Start menu, tray, virtual desktop hotkeys & **2-line stacked CPU/GPU temperature pills**. |
| **Explorer Replacement** | `rust-explorer.exe` / `rs-shell.exe` | Native Rust file manager and desktop shell with `Progman`/`WorkerW` support for live wallpapers. |
| **File Search** | `rs.exe` / `rs-launcher.exe` | Instant NTFS file search (`Alt+Space`). Optional Windows Search replacement. |
| **Task Manager** | `Task manager.exe` | Fast native monitor for processes, CPU, RAM, disks, network & GPU. |
| **Settings** | `rust-settings.exe` | Display, sound, theme, personalization & system controls (`Win+I`). |
| **Shortcuts** | `rust-shortcuts.exe` | Global and per-window hotkey editor with conflict detection. |
| **Photo Viewer** | `photoview.exe` | Instant image viewer with EXIF rotation and `Open with` integration. |
| **Disk Analysis** | `wiztree.exe` | NTFS MFT disk space treemap analyzer. |
| **Utilities Bundle** | `wintools.exe` | Optional lightweight Notepad, Calculator, Regedit, Event Viewer, Device Manager, Disk Management, Player & Notifications. |
| **Debloat / Purge** | `debloat.exe` / `purge.exe` | Optional reversible Windows cleanup (`debloat`) and permanent inbox-app removal (`purge`). |

> **Compatibility:** Live wallpaper tools that attach to `Progman` → `0x052C` → child `WorkerW` (such as Wallpaper Engine or Piko/HAXEWallpaper) work alongside WinHAXE Explorer. Keep WinHAXE's own built-in video wallpaper disabled if you use another wallpaper engine.

### What's New in `v0.9.7`

- **Smooth 1:1 Desktop Icon Dragging:** Desktop drag previews (`desk_alpha::DragGhost`) now track the mouse cursor smoothly pixel-by-pixel instead of teleporting between discrete grid cells, snapping cleanly into the nearest free grid slot on release — combining normal icon sizing with silky-smooth movement on high-refresh displays.

### What's New in `v0.9.6`

- **Clean Desktop Icon Dragging (No Enlarged 96×96 Shell Thumbnail):** Desktop icon drags in `rust-explorer` now use plain OLE `DoDragDrop` with a dedicated `IDropSource` and suppress `IDropTargetHelper` on the desktop itself — eliminating the oversized white-bordered 96×96 Shell card and `→ Move` tooltip that stacked over the normal-sized desktop drag ghost, while keeping cross-window drag-and-drop into Explorer, folders, Recycle Bin, and third-party apps fully intact.

### What's New in `v0.9.5`

- **Independent Network & Sound Icon Sizing (`16–28 px`):** Fixed the `11/16` height squash on system status glyphs (Network, Sound, Battery) and added a dedicated **Network & sound icons** size setting (`Auto 20 px`, `16–28 px`) in both Bar Settings and WinHAXE Settings — scaling system status icons cleanly without enlarging open app icons.
- **MSI Afterburner Shared Memory CPU/GPU Temperature Fallback:** Added `MAHMSharedMemory` (MSI Afterburner) as an automatic offline fallback alongside HWiNFO64 Shared Memory, HWiNFO64 Gadget registry (expanded AMD Ryzen sensor matching), AMD ADL2, and NVIDIA NVML.

### What's New in `v0.9.4`

- **Recycle Bin Icon Views, Live Thumbnails & `Ctrl + MouseWheel` Zoom:** WinHAXE's Recycle Bin (`rust-explorer --bin`) now supports **Details**, **Medium icons**, **Large icons**, and **Extra large icons** via the header **View** button, right-click menu, `Ctrl+Shift+1/2/3/6`, or `Ctrl + MouseWheel` zoom.
- **Async File & Photo Previews:** Deleted photos, videos, and documents render real thumbnails asynchronously from their `$R*` data files via `IShellItemImageFactory`, falling back cleanly to crisp high-DPI `SHIL_EXTRALARGE`/`SHIL_JUMBO` system icons while remembering your chosen view mode across launches.

### What's New in `v0.9.3`

- **Side-by-Side Live Taskbar Window Previews Fixed:** Hovering or left-clicking a grouped taskbar icon with multiple windows now reliably shows side-by-side live DWM thumbnail preview cards instead of falling back to the vertical app menu.
- **Offline-Safe Manual Release Check in Settings:** Added a **Check for new releases (GitHub)** entry in **WinHAXE Updates** and **About** that opens the official GitHub Releases page in your default browser via `ShellExecuteW` — preserving the strict **100% offline / 0 HTTP DLL** guarantee.

### Live CPU & GPU Temperature Pills (`v0.9.2`)

Taskbar performance widgets now render as clean **2-line stacked pills** — usage on top, live temperature (`°C`) underneath:

```text
CPU 6%     GPU 8%
 51°C       48°C
```

- **100% Offline Sensors:** No drivers or network calls — reads **CPU °C** from HWiNFO64 Shared Memory (`Global\HWiNFO_SENS_SM2`), HWiNFO64 Gadget registry (`HKCU\Software\HWiNFO64\VSB`), or PDH ACPI Thermal Zone; reads **GPU °C** from AMD ADL2 (`atiadlxx.dll`), NVIDIA NVML (`nvml.dll`), or HWiNFO64 Shared Memory.
- **Zero UI Stalls:** Sampled asynchronously every 2 seconds on a background worker thread.
- **Toggleable:** Enabled by default; switch on/off via **Bar settings → Widgets → CPU and GPU temperatures** or **WinHAXE Settings → Taskbar → Buttons & widgets**.

### Download & Install

1. Download **`WinHAXE.exe`** from the [latest release](https://github.com/imhaxebro/winhaxe/releases/latest) (Windows 10/11, x64).
2. Right-click → **Run as administrator**. *(Because this is an unsigned local build, Windows SmartScreen will display a warning — verify the SHA-256 hash on the release page or build from source below.)*
3. Pick only the components you want and click **Install** (or choose **Try for 15 minutes without installing** to test the bar without changing the system).
4. **Reversible uninstall:** Every modified registry key and service state is journaled. Click **Remove WinHAXE** inside the installer or uninstall **WinHAXE** from Windows Settings → Installed apps to restore stock Windows.

> [!WARNING]
> **Read before installing:** Replacing Windows Search, the taskbar, or `explorer.exe` changes shell behavior. Try it on a spare PC/VM first or ensure System Protection is enabled so Windows can create a restore point.

### Build From Source

Requires Windows 10/11 x64, Rust (`stable`), and MSVC Build Tools (with `rc.exe` and `dumpbin.exe`).

```powershell
git clone https://github.com/imhaxebro/winhaxe.git
cd winhaxe
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

The self-contained installer is written to:

```text
target\release\WinHAXE.exe
```

Verify zero outbound HTTP DLL imports across the launcher and all 20 bundled payload binaries:

```powershell
$dumpbin = Get-ChildItem 'C:\Program Files (x86)\Microsoft Visual Studio', 'C:\Program Files\Microsoft Visual Studio' -Recurse -Filter 'dumpbin.exe' |
  Where-Object { $_.FullName -match 'Hostx64\\x64\\dumpbin\.exe' } | Select-Object -First 1 -ExpandProperty FullName
$exes = @((Get-Item target\release\WinHAXE.exe)) + @(Get-ChildItem payload -Filter '*.exe')
foreach ($exe in $exes) {
  $out = & $dumpbin /nologo /imports $exe.FullName | Out-String
  if ($out -match '(?im)^\s*(winhttp|wininet|urlmon|dnsapi)\.dll\s*$') { Write-Host "BAD: $($exe.Name)" }
}
```

---

<a id="türkçe"></a>
## Türkçe

**WinHAXE**, Windows 10/11 (x64) için %100 offline, kaynak kodundan denetlenip derlenmiş ve otomatik güncelleyicisi tamamen sökülmüş yerel (native) Rust masaüstü paketidir. .NET veya Electron içermez; tüm bileşenler tek bir `WinHAXE.exe` kurulum dosyasında toplanır.

### Güvenlik ve %100 Offline Yapı

Derleme öncesinde tüm dış ağ bağlantıları, indiriciler ve otomatik güncelleme görevleri kaynak kod düzeyinde kaldırıldı:

- **Sıfır HTTP / Ağ DLL İçe Aktarımı:** Derlenen **21 / 21** `.exe` dosyasının hiçbirinde `winhttp.dll`, `wininet.dll`, `urlmon.dll` veya `dnsapi.dll` yoktur (`dumpbin /imports` ile doğrulandı).
- **Otomatik Güncelleyici Yok:** `WinRust-update` zamanlanmış görevi devre dışıdır ve sistemde varsa silinir. Arka planda açılışta veya saatlik hiçbir güncelleme kontrolü çalışmaz.
- **Dış Ağ Çağrıları Kapatıldı:**
  - `common/src/dev_updates/*` — `winhttp` ve dış HTTP istemcileri offline stub ile değiştirildi.
  - `common/src/mods.rs` & `plugins/topbar/src/shot/upload.rs` — tüm `curl.exe` indirme/yükleme yolları kaldırıldı.
  - `common/src/portal.rs` — `msftconnecttest.com` TCP yoklamaları kapatıldı.
  - `plugins/rust-settings` — uzak duvar kağıdı indirme ve `WinInet` bağımlılıkları kaldırıldı.
  - `plugins/rusty-lyrics` & `plugins/view-bar-spotify` — uzak `Web_Http` çağrıları kaldırıldı.
  - `tools/winrust-dev-dl` — offline modda anında kapanır.
- **Canlı Çalışma Kontrolü:** Windows 11 üzerinde çalışan tüm WinHAXE süreçlerinde **`TCP=0, UDP=0`** açık soket doğrulandı.
  *(Not: `Task manager.exe` ve `topbar.exe` yalnızca yerel `127.0.0.1` loopback testi ve yerel Wi-Fi adaptör kontrolü için `ws2_32.dll` içerir.)*

### İçerdiği Bileşenler

| Bileşen | Dosya | Açıklama |
| :--- | :--- | :--- |
| **Görev Çubuğu** | `topbar.exe` / `reshell.exe` | Hafif Windows 11 tarzı alt çubuk, Başlat menüsü, sistem tepsisi, sanal masaüstü kısayolları ve **2 satırlı CPU/GPU sıcaklık göstergeleri**. |
| **Explorer Değişimi** | `rust-explorer.exe` / `rs-shell.exe` | Yerel Rust dosya yöneticisi ve masaüstü kabuğu (canlı duvar kağıdı araçlarıyla `Progman`/`WorkerW` uyumlu). |
| **Dosya Arama** | `rs.exe` / `rs-launcher.exe` | Anında NTFS dosya araması (`Alt+Space`). İsteğe bağlı Windows Arama değişimi. |
| **Görev Yöneticisi** | `Task manager.exe` | İşlemler, CPU, RAM, disk, ağ ve GPU için hızlı yerel izleyici. |
| **Ayarlar** | `rust-settings.exe` | Ekran, ses, tema, kişiselleştirme ve sistem ayarları (`Win+I`). |
| **Kısayollar** | `rust-shortcuts.exe` | Çakışma kontrollü genel ve pencere içi kısayol düzenleyici. |
| **Fotoğraf Görüntüleyici** | `photoview.exe` | EXIF döndürme destekli hızlı resim görüntüleyici (`Birlikte aç` menüsüne eklenir). |
| **Disk Analizi** | `wiztree.exe` | NTFS MFT üzerinden saniyeler içinde görsel disk alanı haritası. |
| **Araç Paketi** | `wintools.exe` | İsteğe bağlı hafif Not Defteri, Hesap Makinesi, Regedit, Olay Görüntüleyici, Aygıt/Disk Yöneticisi, Oynatıcı ve Bildirimler. |
| **Debloat / Purge** | `debloat.exe` / `purge.exe` | İsteğe bağlı geri alınabilir temizlik (`debloat`) ve kalıcı gömülü uygulama kaldırma (`purge`). |

> **Canlı Duvar Kağıdı Uyumu:** `Progman` → `0x052C` → çocuk `WorkerW` kullanan canlı duvar kağıdı motorları (Wallpaper Engine veya Piko/HAXEWallpaper) WinHAXE Explorer ile uyumlu çalışır. Başka bir duvar kağıdı motoru kullanıyorsanız WinHAXE'nin dahili video duvar kağıdını kapalı bırakın.

### `v0.9.7` Yenilikleri

- **Masaüstünde Akıcı 1:1 Simge Sürükleme:** Masaüstü sürükleme önizlemesi (`desk_alpha::DragGhost`) artık ~100 px'lik ızgara kareleri arasında zıplayarak kasma hissi yaratmak yerine fare imlecini piksel piksel akıcı biçimde takip eder ve bırakıldığında en yakın boş ızgara hücresine hizalanır.

### `v0.9.6` Yenilikleri

- **Masaüstünde Temiz Simge Sürükleme (Büyüyen 96×96 Kabuk Kutusu Kaldırıldı):** `rust-explorer` masaüstü sürüklemelerinde artık özel `IDropSource` ile saf OLE `DoDragDrop` kullanılır ve masaüstü hedefinde `IDropTargetHelper` bastırılır — böylece normal boyuttaki sürükleme simgesinin üstüne binen dev beyaz çerçeveli 96×96 Windows önizleme kutusu ve `→ Taşı` etiketi tamamen kaldırılır; klasörlere, Geri Dönüşüm Kutusuna ve dış pencerelere sürükle-bırak eksiksiz çalışmaya devam eder.

### `v0.9.5` Yenilikleri

- **Bağımsız Ağ ve Ses Simgeleri Boyutu (`16–28 px`):** Sistem durumu simgelerindeki (Ağ, Ses, Pil) `11/16` yükseklik sıkışması düzeltildi ve hem Çubuk Ayarları hem WinHAXE Ayarlar'a açık uygulama simgelerini büyütmeden çalışan bağımsız **Ağ ve ses simgeleri** boyutu (`Otomatik 20 px`, `16–28 px`) eklendi.
- **MSI Afterburner Paylaşılan Bellek CPU/GPU Sıcaklık Desteği:** HWiNFO64 Paylaşılan Bellek, HWiNFO64 Gadget kayıt defteri (genişletilmiş AMD Ryzen sensör eşleştirmesi), AMD ADL2 ve NVIDIA NVML yanına `MAHMSharedMemory` (MSI Afterburner) otomatik %100 offline yedek okuyucusu eklendi.

### `v0.9.4` Yenilikleri

- **Geri Dönüşüm Kutusu Simge Görünümleri, Önizlemeler ve `Ctrl + Fare Tekerleği` Yakınlaştırma:** WinHAXE Geri Dönüşüm Kutusu (`rust-explorer --bin`) artık üst çubuktaki **Görünüm** düğmesi, sağ tık menüsü, `Ctrl+Shift+1/2/3/6` kısayolları veya `Ctrl + Fare Tekerleği` ile **Ayrıntılar**, **Orta boy simgeler**, **Büyük simgeler** ve **Çok büyük simgeler** arasında geçiş yapar.
- **Asenkron Fotoğraf ve Dosya Önizlemeleri:** Silinen fotoğraf, video ve belgeler `$R*` veri dosyalarından `IShellItemImageFactory` ile arka planda gerçek önizleme olarak yüklenir; önizlemesi olmayan öğelerde yüksek DPI `SHIL_EXTRALARGE`/`SHIL_JUMBO` sistem simgeleri gösterilir ve seçilen görünüm modu hatırlanır.

### `v0.9.3` Yenilikleri

- **Yan Yana Canlı Görev Çubuğu Pencere Önizlemeleri Düzeltildi:** Birden fazla açık penceresi olan birleştirilmiş görev çubuğu simgelerinin üzerine gelindiğinde veya sol tıklandığında artık dikey menü yerine Windows tarzı yan yana canlı DWM önizleme kartları açılır.
- **Ayarlar'da %100 Offline Sürüm Kontrol Bağlantısı:** **WinHAXE Güncellemeleri** ve **Hakkında** sayfalarına `ShellExecuteW` ile varsayılan tarayıcıda GitHub Releases sayfasını açan **Yeni sürümleri kontrol et (GitHub)** düğmesi eklendi — **0 HTTP DLL / %100 offline** garantisi korunur.

### 2 Satırlı CPU & GPU Sıcaklık Göstergeleri (`v0.9.2`)

Görev çubuğundaki performans kartları artık **üstte kullanım, altta sıcaklık (`°C`)** olacak şekilde 2 satırlı gösterilir:

```text
CPU 6%     GPU 8%
 51°C       48°C
```

- **%100 Offline Sensörler:** Sürücü veya ağ bağlantısı gerekmez — **CPU °C** için HWiNFO64 Paylaşılan Bellek (`Global\HWiNFO_SENS_SM2`), HWiNFO64 Gadget kayıt defteri (`HKCU\Software\HWiNFO64\VSB`) veya PDH ACPI Thermal Zone; **GPU °C** için AMD ADL2 (`atiadlxx.dll`), NVIDIA NVML (`nvml.dll`) veya HWiNFO64 Paylaşılan Bellek okunur.
- **Sıfır Takılma:** Arka plan iş parçacığında 2 saniyede bir önbellekli olarak yenilenir.
- **Aç/Kapat Seçeneği:** Varsayılan olarak açıktır; **Çubuk ayarları → Araçlar → CPU ve GPU sıcaklıkları** veya **WinHAXE Ayarlar → Görev çubuğu → Düğmeler ve pencere öğeleri** bölümünden yönetilebilir.

### İndirme ve Kurulum

1. [Son sürümden](https://github.com/imhaxebro/winhaxe/releases/latest) **`WinHAXE.exe`** dosyasını indirin (Windows 10/11, x64).
2. Sağ tık → **Yönetici olarak çalıştır** seçin. *(İmzasız yerel derleme olduğu için Windows SmartScreen uyarısı gösterebilir; sürüm sayfasındaki SHA-256 değerini doğrulayabilir veya yukarıdaki komutla kendiniz kaynaktan derleyebilirsiniz.)*
3. İstediğiniz bileşenleri seçip **Yükle** deyin (sistemi değiştirmeden denemek için **Yüklemeden 15 dakika dene** seçeneğini kullanabilirsiniz).
4. **Tamamen geri alınabilir:** Değiştirilen kayıt defteri ve hizmet değerleri kaydedilir. Kurucudaki **WinHAXE'u kaldır** düğmesiyle veya Windows Ayarlar → Yüklü uygulamalar üzerinden tek seferde eski Windows'a dönebilirsiniz.

> [!WARNING]
> **Kurulumdan önce okuyun:** Windows Arama, görev çubuğu veya `explorer.exe` değişimi sistem kabuğu davranışını etkiler. Mümkünse Sistem Koruması'nı açık tutun (geri yükleme noktası için) veya önce yedek makinede/VM'de deneyin.

### Kaynaktan Derleme

Gereksinimler: Windows 10/11 x64, Rust (`stable`) ve MSVC Build Tools (`rc.exe` ve `dumpbin.exe` dâhil).

```powershell
git clone https://github.com/imhaxebro/winhaxe.git
cd winhaxe
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

Kurulum dosyası `target\release\WinHAXE.exe` konumunda oluşturulur.

---

<a id="credits--license"></a>
## Credits & License / Teşekkür ve Lisans

WinHAXE is built on top of the open-source [**HuhDept/WinRust**](https://github.com/HuhDept/WinRust) project. Huge respect and thanks to its author and contributors — this edition preserves the core native Rust architecture while applying strict 100% offline security hardening, removing the auto-updater, and adding WinHAXE branding.

WinHAXE, açık kaynaklı [**HuhDept/WinRust**](https://github.com/HuhDept/WinRust) projesinin üzerine inşa edilmiştir. Emeği geçen geliştiricilere teşekkürler — bu sürüm, çekirdek yerel Rust mimarisini koruyarak %100 offline güvenlik sertleştirmesi, otomatik güncelleyicinin kaldırılması ve WinHAXE markalamasıyla hazırlanmıştır.

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT License](LICENSE-MIT) at your option (same dual license as upstream WinRust).
