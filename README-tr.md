# QSolver

Türkçe | [English](README.md)

Ekrandaki soruyu seç, yapay zekanın cevabı hemen altında ince bir çubukta çıksın. Windows 10 ve 11 içindir.

![Cevap çubuğu](docs/images/bar.png)

[Son sürümü indir](https://github.com/emi-ran/QSolver/releases/latest)

## Özellikler

- `Ctrl+Shift+Q` ile sorunun üstünü çiz, cevabı oku. Kısayol değiştirilebilir.
- Çoktan seçmeli, boşluk doldurma, doğru/yanlış, eşleştirme ve açık uçlu sorularda çalışır.
- Gemini ya da OpenAI uyumlu herhangi bir endpoint kullanılabilir: OpenRouter, kendi sunucun gibi.
- Birden çok sağlayıcı ve anahtar eklenir, açılıp kapatılır, sabit sırayla ya da dönüşümlü kullanılır. Biri hata verir veya sınıra takılırsa sıradaki devreye girer.
- Her çözüm ekran görüntüsü, adımları ve süresiyle saklanır, içinde aranabilir.
- Yalnız cevap modu, üç düşünme seviyesi, Windows ile başlatma, açık ve koyu tema, Türkçe ve İngilizce arayüz.

![Çözümler](docs/images/solutions.png)

![Sağlayıcılar](docs/images/providers.png)

## Kurulum

1. [Releases](https://github.com/emi-ran/QSolver/releases/latest) sayfasından `setup.exe` dosyasını indirip çalıştır. Kurulum dosyası imzalı olmadığı için Windows uyarı gösterebilir.
2. Bir sağlayıcı ekle. Gemini için [Google AI Studio](https://aistudio.google.com/apikey) anahtarı yeterli.
3. `Ctrl+Shift+Q` ile bir soru seç.

QSolver saatin yanında çalışmaya devam eder. Tamamen kapatmak için simgesine sağ tıklayıp Çıkış'ı seç.

### 1. sürümden geçiş

1. Önce eski QSolver'dan çık, yoksa kısayolu o tutar.
2. 2. sürümü kur. İlk ekranda, sonra da Ayarlar'da eski anahtarlarını ve çözümlerini aktarmayı önerir.
3. Her şey yerindeyse eski `QSolver.exe` dosyasını silebilirsin.

Aktarma yalnız kopyalar. Eski dosyalar `%APPDATA%\QSolver` içinde kalır; 1. sürüm anahtarları orada düz yazıyla tuttuğu için, işin bitince o klasörü sil.

## Verilerin

| Ne | Nerede |
|---|---|
| Ayarlar, sağlayıcılar, geçmiş ve ekran görüntüleri | `%APPDATA%\com.emiran.qsolver` |
| API anahtarları | Windows Kimlik Bilgisi Yöneticisi |

Seçtiğin görüntü yalnız kullandığın sağlayıcıya gider.

## Geliştirme

Tauri 2, Rust ve Svelte 5 ile yazıldı. Node.js, Rust ve Visual Studio C++ derleme araçları gerekir.

```powershell
npm install
npm run tauri dev
npm run check
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

Arayüz `src/`, Windows tarafı `src-tauri/` içinde; aralarındaki komut ve olaylar [docs/contract.md](docs/contract.md) dosyasında. `npm run dev` arayüzü örnek veriyle tarayıcıda açar.

## Lisans

MIT, bkz. [LICENSE](LICENSE).

Fikriyle bu projeyi başlatan **Bayazıt S.**'ye özel teşekkürler.
