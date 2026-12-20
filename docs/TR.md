# Wildlight OS 0.0.2 · Afterglow

[İndirmeler](https://github.com/Nec0ti/wildlight-os/releases/tag/v0.0.2)

Klasik BIOS ve 16 MiB RAM ile x86-64 QEMU'da denendi. Telefon ve ESP32
desteği yok. Diskler şifresiz. Gerçek kişisel bilgilerini kullanma.

## Kalıcı kullanım

QCOW2 dosyasını indir. İlk komutla bir kez çalışma kopyası oluştur.
Sonraki açılışlarda yalnızca ikinci komutu kullan.

```sh
cp -n wildlight-0.0.2-x86_64.qcow2 benim.qcow2
qemu-system-x86_64 -m 16 -drive file=benim.qcow2,format=qcow2,if=ide,index=0
```

ISO tek başına geçici çalışır. Kalıcılık için ISO ile data.img dosyasını
birlikte indir. Her açılışta aynı benim.img dosyasını kullan.

```sh
cp -n wildlight-0.0.2-data.img benim.img
qemu-system-x86_64 -m 16 -boot d -cdrom wildlight-0.0.2-x86_64.iso \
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
