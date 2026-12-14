# Controller Starter

**Xbox kontrolcünü aç — Steam açılır. Kapat — oyun ve Steam kapanır.**

Windows'ta konsol gibi bir deneyim, %100 saf Rust ile yeniden yazıldı: kontrolcüyü eline al, oyna, bırak. Klavye yok, fare yok, PowerShell yok, harici çalışma zamanı yok. Bildirim alanında sessizce çalışır.

[🇬🇧 English](README.md) · 🇹🇷 Türkçe

![Build](https://github.com/SametEge/ControllerStarter/actions/workflows/build.yml/badge.svg)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6)
![Rust](https://img.shields.io/badge/Rust-100%25-1ED760?logo=rust&logoColor=white)
![Lisans](https://img.shields.io/badge/lisans-MIT-green)
![Bağımlılık](https://img.shields.io/badge/ba%C4%9F%C4%B1ml%C4%B1l%C4%B1k-yok-brightgreen)

<p align="center">
  <img src="docs/app-tr.png" alt="Controller Starter durum ve ayarlar penceresi" width="460">
</p>

---

## İçindekiler

- [Ne yapıyor?](#ne-yapıyor)
- [Hızlı başlangıç](#hızlı-başlangıç)
- [Tepsi simgesi](#tepsi-simgesi)
- [Nasıl çalışıyor?](#nasıl-çalışıyor)
- [Gereksinimler](#gereksinimler)
- [Proje yapısı](#proje-yapısı)
- [Ayarlar](#ayarlar)
- [Sorun giderme](#sorun-giderme)
- [Güvenlik ve gizlilik](#güvenlik-ve-gizlilik)
- [İkili dosyalar hakkında](#i̇kili-dosyalar-hakkında)
- [Kaldırma](#kaldırma)
- [Lisans](#lisans)

---

## Ne yapıyor?

| Olay | Sonuç |
|---|---|
| Kontrolcü bağlandı (Bluetooth, USB veya Xbox Wireless Adapter) | Steam açılır — varsayılan olarak **Big Picture** modunda |
| Kontrolcü kapandı veya bağlantısı koptu | Açık Steam oyunu nazikçe (`WM_CLOSE`) kapatılır, ardından Steam temizce kapanır |
| Kontrolcü bir anlığına koptu | Hiçbir şey olmaz — bekleme süresi dolmadan geri gelirse oyunun çalışmaya devam eder |
| Kontrolcü açıkken Steam'den sen çıktın | Steam yeniden açılmaz; kontrolcüyü kapatıp açman beklenir |

### v2 (Rust) ile gelen yenilikler

- **%100 saf Rust yerel ikililer** — PowerShell betiği yok, .NET yok, WebView2 yok, Node.js yok.
- **Ultra hafif arka plan servisi** — tepside beklerken GPU/OpenGL bağlamı tutmaz (~4–8 MB RAM, ~%0 CPU). Ayarlar penceresi yalnızca açtığında başlatılır ve kapattığın anda GPU belleğini tamamen serbest bırakır.
- **Canlı durum paneli** — bağlı oyuncu slotlarını (`P1`–`P4`), kablosuz pil seviyesini veya kablolu durumunu, Steam durumunu ve algılanan Steam oyununu anlık gösterir.
- **Şeffaf Windows otomatik başlatma** — Görev Yöneticisi ve *Ayarlar → Uygulamalar → Başlangıç* listesinde görünen standart Başlangıç klasörü kısayolunu kullanır, Windows'un `StartupApproved` durumunu okur ve eski v1 Zamanlanmış Görev kaydını otomatik temizler.
- **Çift dilli arayüz** — pencere başlığından anında `Oto / TR / EN` geçişi.

---

## Hızlı başlangıç

### Seçenek 1 — Tek dosyalık kurulum (önerilen)

1. [Son sürümden](https://github.com/SametEge/ControllerStarter/releases/latest) **`ControllerStarterSetup.exe`** dosyasını indir.
2. Çalıştır, seçeneklerini belirle ve **Kur**'a bas.
3. Kontrolcünü aç.

<p align="center">
  <img src="docs/setup-tr.png" alt="Controller Starter kurulum penceresi" width="440">
</p>

Kurulum dosyası içine `ControllerStarter.exe` gömülü tek bir Rust yürütülebilir dosyasıdır. Yönetici izni istemeden `%LOCALAPPDATA%\Programs\Controller Starter` altına kurar, Başlat menüsü ve isteğe bağlı masaüstü kısayolu oluşturur ve *Ayarlar → Uygulamalar → Yüklü uygulamalar* altına standart kayıt düşer. Eski v1 kurulumu üzerine kurulduğunda mevcut `config.json` ayarlarını korur ve eski PowerShell dosyalarını temizler.

### Seçenek 2 — Taşınabilir tek dosya

[Son sürümden](https://github.com/SametEge/ControllerStarter/releases/latest) doğrudan **`ControllerStarter.exe`** dosyasını indir, yazılabilir herhangi bir klasöre koy ve çalıştır. `config.json` ve `logs/` doğrudan `.exe` dosyasının yanında oluşur.

### Seçenek 3 — Kaynaktan derlemek

[Rust araç zinciri](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`) gerektirir:

```powershell
git clone https://github.com/SametEge/ControllerStarter.git
cd ControllerStarter

# 1. Ana uygulamayı derle
cargo build --release --locked -p controller-starter-app

# 2. (İsteğe bağlı) ControllerStarter.exe'yi içine gömen kurulum dosyasını derle
cargo build --release --locked -p controller-starter-setup
```

Terminalden tek seferlik teşhis raporu almak için:

```powershell
.\target\release\ControllerStarter.exe --once
```

---

## Tepsi simgesi

Controller Starter saatin yanındaki bildirim alanında sessizce durur. Simgenin rengi güncel durumu gösterir:

| Simge | Anlamı |
|---|---|
| 🟢 Zümrüt Yeşili | Oyun oturumu açık — Steam kontrolcün için başlatıldı |
| ⚪ Gri-Arduvaz | Hazır, kontrolcü bekleniyor |
| 🟠 Turuncu | Beklemede (Steam'den sen çıktın ya da duraklatıldı) — kontrolcüyü kapatıp açınca tekrar hazırlanır |

- **Çift tık:** Durum ve Ayarlar penceresini açar veya öne getirir.
- **Sağ tık:** *Durum ve Ayarlar*, *Steam'i Aç*, *Duraklat / Devam et*, *Log dosyasını aç* ve *Çıkış* menüsü.
- **Explorer yeniden başlarsa:** `TaskbarCreated` mesajını dinleyerek simgeyi otomatik geri getirir.

> Windows yeni tepsi simgelerini varsayılan olarak gizler. Saatin yanındaki **˄** okuna tıkla, sonra gamepad simgesini görev çubuğuna sürükleyip sabitle.

---

## Nasıl çalışıyor?

Kontrolcü algılama doğrudan **XInput** üzerinden (`xinput1_4.dll` → `xinput1_3.dll` → `xinput9_1_0.dll`) `XInputGetState` ve `XInputGetBatteryInformation` çağrılarıyla yapılır. Windows'a doğrudan "şu anda bağlı bir gamepad var mı?" diye sorulduğu için kontrolcünün uykuya geçmesi veya pilinin bitmesi anında algılanır.

Watcher küçük ve deterministik bir durum makinesidir:

```text
Waiting   ── kontrolcü 2 sn bağlı ────────────►  Steam açılır  ──►  Active
Active    ── kontrolcü 20 sn yok ─────────────►  oyun + Steam kapanır  ──►  Waiting
Active    ── kullanıcı Steam'i kapattı ───────►  Suspended
Suspended ── kontrolcü 20 sn kapalı ──────────►  Waiting  (tekrar hazır)
```

`Suspended` durumu, kontrolcü hâlâ açıkken Steam'den kendi isteğinle çıktığında Steam'in döngü halinde tekrar açılmasını önler.

**Ayrık süreç mimarisi.** Windows başlangıcında çalışan `ControllerStarter.exe --minimized` yalnızca hafif bir Win32 tepsi ve izleme servisidir, GPU bağlamı açmaz. Pencereyi açtığında yerel Windows Named Pipe (`\\.\pipe\ControllerStarter_SametEge`, uzak istemcilere kapalı) üzerinden konuşan `ControllerStarter.exe --window` başlatılır ve kapattığında bellekten tamamen silinir.

**Oyun tespiti.** Bir işlem yalnızca çalıştırılabilir dosyası bir Steam kütüphanesinin `steamapps\common\` klasörü altındaysa oyun sayılır. Kütüphane yolları `steamapps\libraryfolders.vdf` dosyasından okunur, yani ikinci veya üçüncü diskteki oyunlar da bulunur.

**Kapatma sırası.** Oyunların üst düzey pencerelerine önce nazikçe `WM_CLOSE` gönderilir (kayıt alabilmeleri için), `gracefulCloseTimeoutSeconds` (varsayılan `15 sn`) dolarsa yalnızca kapanmayan oyun işlemi sonlandırılır. Steam, Valve'ın temiz çıkış yolu olan `steam.exe -shutdown` ile kapatılır.

---

## Gereksinimler

- Windows 10 veya Windows 11 (64-bit)
- Steam
- XInput uyumlu kontrolcü: Xbox Series X|S, Xbox One, Xbox 360 ve XInput destekli üçüncü parti kontrolcüler
- Ayarlar ve kurulum arayüzü için OpenGL 2.0+ destekli grafik sürücüsü *(arka plan tepsi servisi ve `--once` komutu GPU gerektirmez)*

> DualShock ve DualSense kontrolcüleri doğrudan XInput cihazı değildir. DS4Windows veya Steam Input gibi bir çeviri katmanı üzerinden kullanıyorsan sorunsuz çalışırlar.

---

## Proje yapısı

```text
ControllerStarter/
├── Cargo.toml                     # Workspace tanımı ve release derleme profili
├── Cargo.lock                     # Sabitlenmiş MIT/Apache-2.0 bağımlılık grafiği
├── crates/
│   ├── core/                      # Saf Rust motoru: XInput, Steam/VDF, işlem, durum makinesi, autostart, IPC, vektör ikon
│   ├── ui/                        # Ortak mat grafit & zümrüt egui tema sistemi, DWM entegrasyonu ve özel bileşenler
│   ├── app/                       # ControllerStarter.exe (tepsi servisi, durum/ayarlar penceresi, --once CLI)
│   └── setup/                     # ControllerStarterSetup.exe (tek dosyalık kurulum ve kaldırma sihirbazı)
├── docs/                          # Gerçek arayüz ekran görüntüleri ve kod imzalama politikası
├── .github/workflows/build.yml    # Tekrarlanabilir CI test, lint ve sürüm derlemesi
├── README.md                      # İngilizce sürüm
├── README.tr.md                   # Bu dosya
└── LICENSE                        # MIT
```

---

## Ayarlar

Sık kullanılan ayarların tamamı doğrudan uygulama penceresindedir. `ControllerStarter.exe` yanında duran `config.json` tüm 17 anahtarı tutar ve v1 ayar dosyalarıyla %100 uyumludur:

| Anahtar | Varsayılan | Açıklama |
|---|---|---|
| `language` | `"auto"` | Arayüz dili: `auto`, `tr` veya `en`. `auto`, Windows dilini izler. |
| `steamExePath` | `""` | Boşsa Windows kayıt defterinden otomatik bulunur. |
| `steamLaunchArgs` | `["-bigpicture"]` | Steam başlatma parametreleri. `[]` normal Steam penceresi açar. |
| `pollIntervalSeconds` | `2` | Kontrolcü durumunun kaç saniyede bir kontrol edileceği. |
| `connectDebounceSeconds` | `2` | Steam açılmadan önce kontrolcünün kaç saniye bağlı kalması gerektiği. |
| `disconnectGraceSeconds` | `20` | **Önemli.** Bağlantı koptuktan sonra kapatmadan önce beklenecek süre. |
| `launchIfControllerAlreadyConnectedAtStartup` | `false` | Windows açılırken kontrolcü zaten açıksa Steam açılsın mı? |
| `closeGamesOnDisconnect` | `true` | Bağlantı kesilince açık Steam oyunu kapatılsın mı? |
| `closeSteamOnDisconnect` | `true` | Bağlantı kesilince Steam kapatılsın mı? |
| `closeSteamOnlyIfLaunchedByThisTool` | `false` | `true` ise, Steam'i elle sen açtıysan ona dokunulmaz. |
| `gracefulCloseTimeoutSeconds` | `15` | Oyun zorla kapatılmadan önce `WM_CLOSE` sonrası tanınan süre. |
| `steamShutdownTimeoutSeconds` | `30` | Steam zorla kapatılmadan önce `-shutdown` sonrası tanınan süre. |
| `showNotifications` | `true` | Windows bildirim alanı uyarıları gösterilsin mi? |
| `extraGameProcessNames` | `[]` | Kapatılacak ek exe adları, ör. `["RiotClientServices.exe"]`. |
| `ignoreProcessNames` | Steam yardımcıları | Asla dokunulmayacak işlem adları. |
| `logEnabled` | `true` | `logs\controller-starter.log` dosyasına kayıt yazılsın mı? |
| `logMaxSizeKB` | `1024` | Log bu boyutu aşınca `.1` olarak döndürülür. |

### İpucu: Xbox 15 dakika hareketsizlik uykusu

**Kablosuz Xbox kontrolcüsü 15 dakika hareketsizlikte kendini kapatır.** Oyun ortasında kısa molalarda oyunun kapanmasını istemiyorsan arayüzdeki hızlı seçim düğmelerinden (`60sn` veya `90sn`) süreyi artırabilir ya da `config.json` dosyasını düzenleyebilirsin:

```json
"disconnectGraceSeconds": 90
```

---

## Sorun giderme

**Sadece şarj etmek için taktığımda Steam açılıyor.**  
Kabloyla bağlı kontrolcü XInput'ta bağlı görünür; Windows şarj ile oynamayı ayırt edemez. `launchIfControllerAlreadyConnectedAtStartup` varsayılan olarak `false` olduğu için açılışta tetiklenmez; çalışırken kısa takmaları elemek için `connectDebounceSeconds` değerini yükseltebilirsin.

**Oyun ortasında kontrolcü uyudu ve oyun kapandı.**  
Durum ve Ayarlar penceresinden bekleme süresini (`60sn` / `90sn`) yükselt.

**Steam açılmıyor.**  
Penceredeki *Steam* satırına bak. *Bulunamadı* yazıyorsa **Gözat...** düğmesiyle `steam.exe` dosyasını seç.

**Kontrolcü algılanmıyor.**  
Kontrolcünün Windows'un `joy.cpl` ekranında göründüğünden emin ol veya terminalde `ControllerStarter.exe --once` çalıştırıp aktif XInput DLL'ini ve slotları kontrol et.

**Tepsi simgesini bulamıyorum.**  
Saatin yanındaki **˄** okuna tıkla ve gamepad simgesini görev çubuğuna sürükleyip sabitle.

**Steam "Steam is shutting down" ekranında takılıyor.**  
İndirme veya bulut kaydı bitiyorken normaldir; `steamShutdownTimeoutSeconds` (varsayılan `30 sn`) dolunca zorla kapatılır. Gerekirse bu süreyi `config.json` içinden uzatabilirsin.

---

## Güvenlik ve gizlilik

Bu araç işlem kapattığı için kapsamı özellikle dar tutulmuştur:

- Yalnızca çalıştırılabilir dosyası bir Steam kütüphanesinin `steamapps\common\` klasörü altında olan işlemler kapatılır (artı `extraGameProcessNames` içine senin eklediklerin).
- Kapatma her zaman önce nazik yoldan (`WM_CLOSE` ve `steam.exe -shutdown`) denenir; zorla sonlandırma yalnızca zaman aşımı dolarsa devreye girer.
- **Yönetici izni istemez** (`asInvoker`), sürücü veya Windows servisi kurmaz.
- **Hiçbir ağ bağlantısı kurmaz** — telemetri, güncelleme kontrolü veya analitik yoktur. Her şey tamamen makinenin içinde kalır.

Otomatik kaydı olmayan oyunlarda kaydedilmemiş ilerleme yine de kaybolabilir; bekleme süresini oynama alışkanlığına göre ayarla.

---

## İkili dosyalar hakkında

Hem `ControllerStarter.exe` hem `ControllerStarterSetup.exe`, etiketlenen commit'ten temiz bir `windows-latest` ortamında [GitHub Actions](.github/workflows/build.yml) tarafından derlenir. Derleme doğrulaması ve SignPath iki aşamalı kod imzalama süreci [kod imzalama politikasında](docs/code-signing-policy.md) açıklanmıştır.

> **Windows 11 Akıllı Uygulama Denetimi (Smart App Control):** SignPath kod imzalama süreci tamamlanana kadar indirilen sürüm dosyaları imzasızdır ve Akıllı Uygulama Denetimi *Açık* durumdaysa bunları engelleyebilir. Bu durumda doğrudan kaynaktan `cargo build --release` ile kendin derleyebilirsin (bkz. [Kaynaktan derlemek](#seçenek-3--kaynaktan-derlemek)). Akıllı Uygulama Denetimi'ni gereksiz yere kapatma — Windows yeniden kurulmadan geri açılamaz.

---

## Kaldırma

- **`ControllerStarterSetup.exe` ile kurulduysa:** **Ayarlar → Uygulamalar → Yüklü uygulamalar** içinden **Controller Starter**'ı kaldır (veya kurulum klasöründe `Uninstall.exe /uninstall` çalıştır).
- **Taşınabilir `ControllerStarter.exe` için:** Pencereden *Windows başlangıcında çalıştır* anahtarını kapat, tepsi menüsünden **Çıkış**'ı seç ve klasörü sil.

---

## Lisans

[MIT](LICENSE) — Samet Ege
