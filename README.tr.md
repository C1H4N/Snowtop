<div align="center">

<img src="assets/snowtop.png" width="96" alt="Snowtop kar tanesi simgesi">

# Snowtop

**Windows 11 masaüstüne sıcak bir yılbaşı.**
Kar yağar; görev çubuğunun ve pencerelerin üstünde birikir. Köşede şömine çıtırdar, ağacın ışıkları yanıp söner,
arada bir de Noel Baba'nın kızağı ekranın üstünden geçer.

[**Snowtop.exe'yi indir**](https://github.com/C1H4N/Snowtop/releases/latest) · [English](README.md)

<img src="assets/demo.gif" width="820" alt="Masaüstüne yağan, bir pencerenin ve görev çubuğunun üstünde biriken kar; şömine, yılbaşı ağacı, kardan adam ve geçen Noel Baba kızağı">

</div>

## Neler yapar

<table>
<tr>
<td width="50%" valign="top"><img src="assets/feature-windows.gif" alt="Pencerenin üstündeki kar, pencere yavaşça sürüklenince onu takip ediyor, hızlı sürüklenince silkelenip düşüyor"><br><b>Pencerelerin üstünde kar.</b> Büyütülmemiş her pencerenin üstünde birikir, küçük buz sarkıtları oluşur. Pencereyi sürükleyince kar da onunla gider; hızlı sürüklersen silkelenip düşer.</td>
<td width="50%" valign="top"><img src="assets/demo-fireplace.gif" alt="Alevleri titreyen şömine ve ışıkları yanıp sönen yılbaşı ağacı"><br><b>Sıcak bir köşe.</b> Alevleri titreyen, kıvılcımlar savuran tuğla bir şömine, raf üstünde yanıp sönen ampuller, yıldızı parlayan ışıklı bir ağaç ve göz kırpıp el sallayan bir kardan adam.</td>
</tr>
<tr>
<td colspan="2"><img src="assets/feature-sweep.gif" alt="Görev çubuğunun üstündeki karın içinden hızlıca geçen fare karı savuruyor"><br><b>Fareyle süpür.</b> Fareyi görev çubuğundaki ya da bir penceredeki karın içinden hızlıca yana doğru geçirince kar savrulur; boşluk yeni yağan karla dolar.</td>
</tr>
<tr>
<td colspan="2"><img src="assets/feature-look.png" alt="Yan yana üç stil: yuvarlak beyaz taneler, buz mavisi kristaller, karışık pastel taneler"><br><b>Sana göre kar.</b> Yuvarlak taneler ya da altı kollu kristaller; beyaz, buz mavisi, sıcak beyaz ya da pastel; dilediğin kadar saydam.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/feature-pointer-snow.png" alt="Yakın çekim: ok imlecinin ucunda ve yazı imlecinin üstünde küçük kar yığınları"><br><b>Fare imlecinde kar.</b> Fareyi biraz kıpırdatmadan bırakınca taneler imlecin üstüne konar; imlecin biçimi ve boyutu ne olursa olsun. Fareyi oynatınca kar dökülür.</td>
<td width="50%" valign="top"><img src="assets/feature-pointer.gif" alt="İmleç karını silkeliyor, hızlı hareket edince arkasında kar tozu bırakıyor, tıklayınca kar serpiyor"><br><b>Kar tozu ve tıklama serpintisi.</b> Hızlı hareket arkada yarım saniyede sönen ince bir kar tozu izi bırakır, tıklama da küçük bir kar serpintisi çıkarır. İmleç efektlerinin her biri ayrı ayrı kapatılabilir.</td>
</tr>
<tr>
<td colspan="2" align="center"><img src="assets/feature-frost.png" width="560" alt="Ekranın üst köşesinden içeri doğru büyüyen tüy biçimli kırağı"><br><b>Camda buzlanma.</b> İsteğe bağlı olarak ekranın üst köşelerinde tüy gibi kırağı. Bir kez çizilir, dururken hiç kaynak harcamaz.</td>
</tr>
</table>

- **Biriken kar.** Taneler rüzgârla savrulur ve görev çubuğunun üstünde, seçtiğin hızda, rüzgârın savurduğu yumuşak yığınlar oluşturur.
- **Noel Baba.** Arada bir kızağıyla ekranın üstünden geçer, arkasında parıltı izi bırakır. Menüden de çağırabilirsin.
- **Klavye ve RGB ışıklar (isteğe bağlı).** Windows Dinamik Aydınlatma'yı destekleyen cihazlar ateşle titreyebilir, ağaç ışıklarıyla parıldayabilir, Noel Baba geçerken altın rengine dönebilir. Varsayılan olarak kapalı.
- **Yoluna çıkmaz.** Tıklamalar her zaman alttaki pencereye geçer. Fare süslerin üstüne gelince saydamlaşırlar. Oyunda, tam ekran videoda, sunumda ve kilit ekranında her şey gizlenir.

## Kaynak kullanımı

Core i7-14650HX ve Intel UHD grafikli bir dizüstünde, 2560×1600 %150, 30 kare/sn, normal kar yağışı, klavye efekti açıkken ölçüldü:

| | |
| --- | --- |
| İşlemci (Görev Yöneticisi) | yaklaşık %0,5 |
| Bellek (çalışma kümesi) | yaklaşık 20 MB |
| Ekran kartı belleği | yaklaşık 24 MB paylaşımlı, tümleşik ekran kartında |
| İndirme | ~0,5 MB tek exe; kurulum ve ek çalışma zamanı yok |

- **Düşük güçlü ekran kartıyla** çizer; oyun dizüstünün harici ekran kartı uyanmaz.
- Tam ekran oyun ve uygulamalarda **çizmeyi bırakır**, kilit ekranında ve ekran kapalıyken **tamamen durur**. Oyun ve videolarda yalnızca klavye ışığı sürer; istersen bunu kapatabilirsin.
- Pilde 20 kare/sn'ye inebilir ya da durabilir (menü → Performans).

## Kurulum

1. [Son sürümden](https://github.com/C1H4N/Snowtop/releases/latest) **Snowtop.exe**'yi indir.
2. Kalıcı bir yere koy, örneğin `%LOCALAPPDATA%\Programs\Snowtop\`.
3. Çalıştır. Bildirim alanında (görev çubuğunun köşesi, **^** okunun altında olabilir) bir kar tanesi belirir.

Bundan sonra Snowtop Windows açılışında başlar; Başlat menüsünde ve Windows aramasında da bulursun. Açılışta başlamasını istemezsen kar tanesine tıklayıp **Windows açılışında başlat**'ı kapat.

Yönetici izni ve kurulum gerekmez. İlk açılışta exe henüz imzalı olmadığı için Windows SmartScreen uyarısı çıkabilir: **Ek bilgi → Yine de çalıştır**'a tıkla (indirilen dosyayı nasıl doğrulayacağın [SSS](#sss)'de).

Gereksinim: Windows 11, 64 bit. Windows 10'da çalışabilir ama test edilmedi.

## Ayarlar

Bildirim alanındaki kar tanesine tıkla. `Snowtop.exe`'yi yeniden çalıştırmak da menüyü açar. **Win+Alt+S** her yerden karı duraklatır ve devam ettirir.

<p align="center"><img src="assets/menu-tr.png" width="520" alt="Kar görünümü alt menüsü açık Snowtop menüsü"></p>

| Menü | Seçenekler |
| --- | --- |
| Kar yağışı | kapalı / az / normal / yoğun / tipi, tane boyutu, rüzgâr |
| Kar görünümü | yuvarlak / kristal / karışık taneler; beyaz / buz mavisi / sıcak beyaz / pastel; saydamlık yok / %20 / %40 / %60 |
| Kar birikintisi | görev çubuğunun üstünde, pencerelerin üstünde, en yüksek seviye, birikme hızı (yavaş / normal / hızlı / çok hızlı), fareyle süpürülebilsin, kapatınca sakla, yavaşça erisin, temizle |
| Fare imleci | duran imlecin üstünde kar birikir, hızlı harekette kar tozu izi, tıklayınca kar serpintisi |
| Süsler | şömine, yılbaşı ağacı, kardan adam, köşelerde buzlanma, şömine solda / sağda, boyut, fare yaklaşınca saydamlaş |
| Işıklar | parıltı / sırayla akan / dönüşümlü / sabit, parlama efekti |
| Noel Baba | kapalı / seyrek / normal / sık, şimdi çağır |
| Klavye ve RGB ışıklar | kapalı / sahneyle uyumlu / şömine ateşi / Noel ışıkları / kar, parlaklık, oyun ve videolarda da sürsün (cihaz yoksa gri) |
| Performans | 20 / 30 / 60 kare/sn, pilde: normal / tasarruf / durdur |
| Görünürlük | ekran görüntüsünde ve paylaşımda gizle, yalnızca 1 Aralık – 6 Ocak arası, seçilen uygulama öndeyken gizle |
| | Tüm ekranlarda kar (birden çok ekran varsa), Duraklat (**Win+Alt+S**), Windows açılışında başlat, Kapat |

Menü, Windows'un görüntü diline göre Türkçe ya da İngilizce açılır.

**Birden çok ekran:** kar her ekrana yağar; şömine, ağaç, kardan adam ve Noel Baba ana ekranda kalır. **Görev çubuğu başka kenardaysa:** kar ekranın altında birikir, görev çubuğunu asla kapatmaz.

### Komut satırı

| | |
| --- | --- |
| `Snowtop.exe --autostart` | başlat ve Windows açılışında başlatmayı aç |
| `Snowtop.exe --uninstall` | açılışta başlatma kaydını ve Başlat menüsü kısayolunu sil, çık |
| `Snowtop.exe --santa` | Noel Baba hemen geçsin (Snowtop çalışmıyorsa başlatır) |
| `Snowtop.exe --lamp-info` | ışıklı cihazların hakkında bir rapor yaz ve aç |

## Klavye ve RGB ışıklar

Snowtop, Windows 11 Dinamik Aydınlatma'nın arkasındaki açık **HID LampArray** standardını kullanır; tek bir markaya bağlı değildir. Rapor kimlikleri ve alan düzeni her cihazın kendi HID tanımından okunur.

> **Şimdilik tek cihazda test edildi:** ASUS ROG Strix G16 (G615JMR), 4 klavye bölgesi ve 12 lambalı ışık çubuğu. Dinamik Aydınlatma destekleyen diğer klavye, fare ve ışık şeritlerinin de çalışması gerekir; çalışsa da çalışmasa da [bize yaz](https://github.com/C1H4N/Snowtop/issues/new?template=lighting_device.yml).

- Efekt varsayılan olarak kapalıdır. Menüden (Klavye ve RGB ışıklar) açılır.
- Snowtop ışıkları yönetirken cihazın kendi efekti durur. Çıkınca, duraklatınca, tam ekran oyunda, bilgisayarı kilitleyince ya da 5 dakika dokunulmayınca geri gelir.
- Renkler Snowtop ile başka bir şey arasında gidip geliyorsa aynı cihazı başka bir uygulama (üreticinin yazılımı ya da Ayarlar → Kişiselleştirme → Dinamik Aydınlatma) da yönetiyordur. Birini seç.

## Kaldırma

1. Kar tanesi → **Başlangıçtan kaldır ve kapat**.
2. `Snowtop.exe`'yi ve Başlat menüsü kısayolunu (`%APPDATA%\Microsoft\Windows\Start Menu\Programs` içindeki `Snowtop.lnk`) sil.
3. İstersen ayarları ve saklanan karı da sil (PowerShell):

```powershell
Remove-Item -Recurse "$env:LOCALAPPDATA\Snowtop", "HKCU:\Software\Snowtop"
```

## Gizlilik

- **İnternete bağlanmaz, veri toplamaz, güncelleme denetlemez.** ("Snowtop hakkında" menüsü yalnızca tıkladığında bu sayfayı tarayıcında açar.)
- Yalnızca şuralara yazar: `HKCU\Software\Snowtop` (ayarlar), `HKCU\...\CurrentVersion\Run` altında `Snowtop` değeri (Windows açılışında başlatma: ilk çalıştırmadan sonra açık, menüden tek tıkla kapanır), Başlat menünde bir `Snowtop.lnk` kısayolu (bir kez oluşturulur; silersen geri gelmez) ve `%LOCALAPPDATA%\Snowtop` (saklanan kar ve hata bildirimleri için küçük bir durum dosyası).
- Kar koyabilmek için pencerelerin yerini okur. Pencerelerin içeriğini ya da başlığını okumaz, onlar hakkında hiçbir şey saklamaz.
- İmleç efektleri için fare imlecinin yerini ve biçimini, bir de ana fare düğmesinin basılı olup olmadığını okur. Klavyeyi okumaz; faren hakkında hiçbir şey saklamaz ya da göndermez.

## SSS

**Windows "Bilgisayarınız Windows tarafından korundu" diyor.**
Exe henüz kod imzalı değil (imza ücretli; [açık kaynak projelere ücretsiz imzayı](#yol-haritası) inceliyoruz). **Ek bilgi → Yine de çalıştır**'a tıkla. Dosyanın GitHub Actions'ın bu kaynak koddan derlediği dosyanın aynısı olduğunu doğrulamak için SHA-256 değerini sürüm notlarındakiyle karşılaştır (`Get-FileHash .\Snowtop.exe`) ya da `gh attestation verify Snowtop.exe --repo C1H4N/Snowtop` çalıştır.

**Kar tanesi simgesini bulamıyorum.**
Saatin yanındaki **^** okuna tıkla. Her zaman görünsün istersen: Ayarlar → Kişiselleştirme → Görev çubuğu → Diğer sistem tepsisi simgeleri → Snowtop. Ya da Snowtop'u Başlat menüsünden yeniden başlat: menü açılır.

**Snowtop, Ayarlar → Uygulamalar → Başlangıç'ta yok.**
O sayfa Windows'un kendi tuttuğu bir listeyi gösterir ve Snowtop'u atlayabilir. Görev Yöneticisi → Başlangıç uygulamaları onu `Snowtop.exe` olarak gösterir. Açılışta başlamayı Snowtop'un kendi menüsünden açıp kapatabilirsin.

**Oyunlarımı yavaşlatır mı?**
Hayır. Tam ekran oyun ve uygulamalarda kendini gizler ve çizimi tamamen durdurur. Oyun ekran kartını değil, tümleşik ekran kartını kullanır. Yalnızca klavye ışığı saniyede 15 küçük güncellemeyle sürer; oyununun ya da klavyenin kendi efektinin devralmasını istersen **Klavye ve RGB ışıklar → Oyun ve videolarda da sürsün**'ü kapat.

**Büyütülmüş tarayıcımın üstünde neden kar yok?**
Bilerek: büyütülmüş pencerenin üstündeki kar sekmeleri ve adres çubuğunu kapatırdı.

**Klavye ışıklarım tepki vermiyor ya da menü "Dinamik Aydınlatma cihazı yok" diyor.**
Snowtop, Windows Dinamik Aydınlatma'yı destekleyen klavye ve RGB cihazlarını yönetir; bunlar Ayarlar → Kişiselleştirme → Dinamik Aydınlatma altında listelenir. Tek renk bölgeli RGB klavyesi olan birçok dizüstü (örneğin bazı Monster, Clevo ve Tongfang modelleri) yalnızca üreticinin kendi uygulamasıyla ayarlanır; Snowtop bunlara henüz ulaşamaz. `Snowtop.exe --lamp-info` çalıştır ve raporla birlikte [bir kayıt aç](https://github.com/C1H4N/Snowtop/issues/new?template=lighting_device.yml): rapor dizüstünün modelini ve ışık arayüzlerini (üretici ve ürün kimlikleri) içerir, kişisel bir bilgi yoktur.

## Kaynaktan derleme

Windows'ta [Rust](https://rustup.rs) (kararlı sürüm, MSVC araç zinciri) gerekir. Simgeyi gömmek için Windows SDK'daki `rc.exe` kullanılır (Visual Studio Build Tools ile gelir); yoksa derleme yine de çalışır.

```powershell
git clone https://github.com/C1H4N/Snowtop
cd Snowtop
cargo build --release
.\target\release\Snowtop.exe
```

## Yol haritası

**Daha kolay ve güvenli kurulum**
- **SmartScreen uyarısı kalksın.** Windows, kod imzası olmayan uygulamalar için uyarı gösterir. [SignPath Foundation](https://signpath.org/) açık kaynak projelere ücretsiz kod imzalama sertifikası veriyor; sürüm iş akışı `Snowtop.exe`'yi bununla imzalayacak.
- **Tek komutla kurulum.** Windows 11'de yerleşik paket yöneticisi [winget](https://learn.microsoft.com/windows/package-manager/winget/) (`winget install Snowtop`) ve geliştiricilerin sık kullandığı [Scoop](https://scoop.sh/) (`scoop install snowtop`) listelerine eklemek.

**Düşündüğümüz fikirler** (benzer uygulamalarda görülenler)
- Yalnızca masaüstü modu: kar pencerelerin önüne değil arkasına yağsın.
- Başka mevsimler: yağmur, sonbahar yaprakları, kiraz çiçekleri.
- Fareyle kardan adam yapmak ya da kartopu atmak; arada bir birikintiyi temizleyen kar küreme aracı.

Ayrıca: daha fazla menü dili ve test edilmiş ışıklı cihaz.

## Lisans

[Apache Lisansı 2.0](LICENSE). Snowtop'u ya da ondan türetilen bir şeyi paylaşırsan [NOTICE](NOTICE) dosyasını da yanında tut.
Snowtop ilk olarak *NoelKar* adlı kişisel bir proje olarak yazıldı.
