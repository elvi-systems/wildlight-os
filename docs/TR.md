---
title: Türkçe
---
# Wildlight OS 0.1.0 · Waypoint

[İndirmeler](https://github.com/Nec0ti/wildlight-os/releases/tag/v0.1.0)

QEMU'da 16 MiB RAM ile ARM64 ve x86-64 üzerinde denendi. Telefon ve ESP32
desteği yok. Diskler şifresiz. Gerçek kişisel bilgilerini kullanma.

## 0.1.0 ile ajan çağrısı

QEMU’da 2 MiB ile sınanan [örnekte](API.md) bir olay doğrudan modüle girer. JSON yanıtı bir öneridir. Kalıcı kayıt oluşmaz. [Sınırlar](LIMITS.md).

## Modül yönetimi

`module list` ile kataloğu aç. `module info urgent` yetkileri ve adımları gösterir. [Kurulum ve örnek](MODULES.md).

## 0.0.10 · UDP soketi, DHCP ve DNS

Ağ varsayılan olarak kapalı. `net on` sonrasında `dhcp`, ardından `socket` ile sonucu oku. [Örnekler](NETWORK.md).

Ağ varsayılan olarak kapalıdır. [QEMU ağ örneğindeki](NETWORK.md)
komutlardan mimarine uygun olanla aç. Wildlight konsolunda `net on` yaz.
İkinci terminalden örnekteki Python istemcisini çalıştır. Gönderdiğin
baytları geri almalısın.

- `net` bağlantı durumunu ve sayaçları gösterir.
- `net off` bağlantıyı keser ve ağ aygıtını durdurur.
- Aynı anda tek TCP bağlantısı desteklenir. IPv4 adresi 10.0.2.15,
  bağlantı noktası 8080. Veriler şifresizdir. Yalnızca yerel testte kullan.
- Ajanlara ağ erişimi verilmedi. Gelen baytlar komut olarak çalıştırılmaz.

## 0.0.8 · Zaman paylaşımı ve watchdog

```text
batch show spin resume
watchdog
mem
idle
```

İlk iş bilerek sonsuz döngüye girer. İkinci iş iki kez kesilir, kaldığı
yerden devam eder ve `resumed` yazar. Watchdog ilk işi dördüncü kesmede
durdurur. Yeni açılmış bir sistemde bu örnekten sonra sayaçlarda
`preemptions=6 stops=1` görmelisin.

Kendi betiklerini çalıştırmak için `spin` ve `resume` yerine en fazla dört
`/agents/...` yolu yazabilirsin. Her iş yalnızca ekrana yazma yetkisi alır.
Dosya okuma veya değişiklik önerisi için tekil `run` komutunu kullan.
Konsol yeni komutu grup bittikten sonra işler. Denetim kullanıcı modunu
kapsar. Çekirdek kilitlenirse cihazı yeniden başlatmaz.
[Teknik ayrıntılar](PREEMPT.md)

## 0.0.7 · Kullanıcı modunda ajanlar

`run` komutu artık ayrı derlenen Rust yorumlayıcısını kullanıcı modunda
çalıştırır. İlk çağrıda çekirdek gömülü ELF dosyasını denetler ve yükler.
Her çalıştırmada geçici bir 4 KiB sayfa kullanılır. Kod için havuz dışında
8 KiB ayrılır. İzinler her çağrıda yeniden verilir.

```text
abi
run /agents/demo
run /agents/demo task
yes
ls
mem
```

İlk çağrı izin alamaz. İkinci çağrı görev önerir. `yes` kaydı onaylar.
`-agent.elf` dosyaları inceleme içindir ve tek başına açılmaz.
Diskten harici ELF yüklenmez. [Teknik sınırlar](ELF.md)

## 0.0.6 · Süreçler ve mesajlaşma

İlk açılışta aşağıdaki komutları sırayla gir. İlk süreç mesajı olduğu gibi
iletir. İkincisi ASCII harflerini büyütür. Konsolda önce merhaba, ardından
MERHABA görürsün. Her sürecin ayrı mesaj sayacı vardır.

```text
spawn echo
spawn upper
link 1 2
send 1 merhaba
ps
unlink 1
stop 2
stop 1
mem
```

Aynı anda dört süreç açabilirsin. Her biri 4 KiB özel veri sayfası alır.
Mesaj sınırı 96 bayttır. Mesaj gelmeden işçiler çalışmaz. Bağlantılar
tek yönlüdür ve yeniden başlatmada silinir. Yerleşik işçiler x86-64'te
Ring 3, ARM64'te EL0 kullanır.

## ARM64 ile başla

wildlight-0.1.0-aarch64.elf ve data.img dosyalarını indir. İlk komutla bir kez disk kopyası oluştur.
Aynı diski iki sanal makineye aynı anda bağlama.

```sh
cp -n wildlight-0.1.0-data.img benim.img
qemu-system-aarch64 -M virt,gic-version=2 -cpu cortex-a53 -smp 1 -m 16 -nic none -nographic \
  -kernel wildlight-0.1.0-aarch64.elf -global virtio-mmio.force-legacy=false \
  -drive file=benim.img,format=raw,if=none,id=wl -device virtio-blk-device,drive=wl
```

**VirtIO persistent** kalıcı kaydın açık olduğunu gösterir. **RAM only**
görürsen kayıtlar kapanışta silinir. QEMU'dan Ctrl+A ardından X ile çık.

## x86-64 ile kalıcı kullanım

QCOW2 dosyasını indir. İlk komutla bir kez çalışma kopyası oluştur.
Sonraki açılışlarda yalnızca ikinci komutu kullan.

```sh
cp -n wildlight-0.1.0-x86_64.qcow2 benim.qcow2
qemu-system-x86_64 -m 16 -drive file=benim.qcow2,format=qcow2,if=ide,index=0
```

ISO tek başına geçici çalışır. Kalıcılık için ISO ile data.img dosyasını
birlikte indir. Her açılışta aynı benim.img dosyasını kullan.

```sh
cp -n wildlight-0.1.0-data.img benim.img
qemu-system-x86_64 -m 16 -boot d -cdrom wildlight-0.1.0-x86_64.iso \
  -drive file=benim.img,format=raw,if=ide,index=0
```

Açılışta **IDE persistent** görmelisin. Snapshot kullanma. Fiziksel disk
bağlama. Çalışma kopyanı derlemenin yenilediği dist klasörü dışında tut.

```text
tree
write /user/identity.md elvi
yes
note ilk kayit
yes
task pil testi
yes
halt
```

QEMU'yu kapatıp aynı diskle aç. `cat /user/identity.md` ve `ls` ile doğrula.
`append` yeni satır ekler. `rm` dosya siler. `cancel` bekleyen işlemi iptal eder.
`/tmp` her açılışta temizlenir. Kalıcı dosyalar [Linux üzerinde dışarı aktarılabilir](FS.md). Kabuk şimdilik ASCII kabul eder.

[Elvi Community License 1.0](https://github.com/Nec0ti/wildlight-os/blob/main/LICENSE) ticari kullanıma izin verir.
Dağıtılan değişikliklerin düzenlenebilir kaynağı aynı lisansla alıcıya
sağlanmalıdır. Özel lisans hukukçu incelemesinden geçmedi.

## 0.0.3 · Bellek ve zamanlayıcı

`mem` 60 KiB'lık yönetilen havuzun kullanımını gösterir. `idle` kesmeleri
sayar. Süreli iş yokken işlemci klavye veya seri port kesmesini bekler.
`audit` bağlı diskteki etkin sektörleri 15 adımda RAM ile karşılaştırır.

```text
mem
after 500 merhaba
every 2000 kontrol
jobs
kill 2
idle
```

Yeni açılan sistemde bu örneğin ilk işi 1, ikincisi 2 numarasını alır.
Süreler milisaniyedir. Bu komutlar yalnızca konsola mesaj yazar.
Zamanlayıcının işleri yeniden başlatmada silinir. `task` ile oluşturulan
yapılacaklar ise onay sonrası bağlı Wildlight diskine kaydedilir.

Eski verilerin için 0.0.2 diskinin yedeğini al ve 0.1.0 ISO'suyla bu kopyayı
birincil IDE diski olarak bağla. CD'den başlat. Boş data.img dosyasını
eski diskin üzerine yazma. `info` çalışan çekirdeğin sürümünü gösterir.

## 0.0.4 · Ajan izinleri

Yeni imajda aşağıdaki örneği çalıştır. İlk deneme yetkisiz olduğu için
reddedilir. İkinci denemede ajan görev önerir. Yalnızca senin yazacağın
`yes` işlemi kaydeder. `cancel` ile vazgeçebilirsin.

```text
abi
cat /agents/demo
run /agents/demo
run /agents/demo task
yes
ls
```

Başka bir örnek için `write /user/preferences.md focus` yazıp `yes` ile
onayla. Bu komut, varsa önceki tercih metninin üzerine yazar. Ardından
`run /agents/focus read=/user/preferences.md show` çalıştır. Metinde
`focus` geçince ekrana öneri gelir. Telefon ayarlarına dokunulmaz.

Yetki yalnızca o çalıştırmaya aittir. Ajanlar en çok 16 satır ve 8 çağrı
kullanabilir. Sistem çağrıları küçük bir yorumlayıcı üzerinden geçer.
Konsolu kullanan kişiye güvenilir. Kullanıcı kimlik doğrulaması yoktur.
Gerçek özel veriler kullanma. Eski disklere örnekler otomatik yazılmaz.
[Komutlar ve örnek kurulumu](AGENTS.md)
