# Wildlight OS 0.0.3 · Stillness

[İndirmeler](https://github.com/Nec0ti/wildlight-os/releases/tag/v0.0.3)

Klasik BIOS ve 16 MiB RAM ile x86-64 QEMU'da denendi. Telefon ve ESP32
desteği yok. Diskler şifresiz. Gerçek kişisel bilgilerini kullanma.

## Kalıcı kullanım

QCOW2 dosyasını indir. İlk komutla bir kez çalışma kopyası oluştur.
Sonraki açılışlarda yalnızca ikinci komutu kullan.

```sh
cp -n wildlight-0.0.3-x86_64.qcow2 benim.qcow2
qemu-system-x86_64 -m 16 -drive file=benim.qcow2,format=qcow2,if=ide,index=0
```

ISO tek başına geçici çalışır. Kalıcılık için ISO ile data.img dosyasını
birlikte indir. Her açılışta aynı benim.img dosyasını kullan.

```sh
cp -n wildlight-0.0.3-data.img benim.img
qemu-system-x86_64 -m 16 -boot d -cdrom wildlight-0.0.3-x86_64.iso \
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
`/tmp` her açılışta temizlenir. Kalıcı dosyalar [Linux üzerinde dışarı
aktarılabilir](FS.md). Kabuk şimdilik ASCII kabul eder.

[Elvi Community License 1.0](../LICENSE) ticari kullanıma izin verir.
Dağıtılan değişikliklerin düzenlenebilir kaynağı aynı lisansla alıcıya
sağlanmalıdır. Özel lisans hukukçu incelemesinden geçmedi.

## 0.0.3 · Bellek ve zamanlayıcı

`mem` 64 KiB'lık yönetilen havuzun kullanımını gösterir. `idle` kesmeleri
sayar. Süreli iş yokken işlemci klavye veya seri port kesmesini bekler.
`audit` bağlı IDE diskindeki etkin sektörleri 15 adımda RAM ile karşılaştırır.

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

Eski verilerin için 0.0.2 diskinin yedeğini al ve 0.0.3 ISO'suyla bu kopyayı
birincil IDE diski olarak bağla. CD'den başlat. Boş data.img dosyasını
eski diskin üzerine yazma. `info` çalışan çekirdeğin sürümünü gösterir.
