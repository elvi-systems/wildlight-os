# Wildlight OS 0.0.1 · İlk Işık

[ISO ve diğer imajlar](https://github.com/Nec0ti/wildlight-os/releases/tag/v0.0.1)

x86-64 sanal makine, klasik BIOS ve 16 MiB RAM ile denendi.
ISO dosyasını sanal CD sürücüsüne tak. UEFI kapalı olmalı.
Telefona veya ESP32'ye yükleme. Fiziksel diske yazma.

```sh
qemu-system-x86_64 -m 16 -boot d -cdrom wildlight-0.0.1-x86_64.iso
```

Önce `task pil testi`, sonra `yes`, ardından `ls` yaz.
`cancel` bekleyen öneriyi iptal eder. `info` doluluk bilgisini,
`help` komutları gösterir. Kayıtlar yalnızca RAM'de tutulur.

İlk sürüm elle yazılan komutları kurallarla işler. Yapay zekâ modeli,
kalıcı dosya sistemi ve Android bağlantısı henüz yok.

## Elvi Community License 1.0 özeti

Kodu inceleyebilir, değiştirebilir ve ticari ürünlerde kullanabilirsin.
Dağıttığın değişikliklerin düzenlenebilir kaynaklarını aynı lisansla
alıcıya sağlamalısın. Kapsanan cihazlarda tamir ve değiştirilmiş yazılım
kurma imkânı korunmalı. Yerel özellikler zorunlu aboneliğe bağlanamaz.
Kullanıcı verisini dışa aktarabilmeli ve üçüncü tarafa iletim için onay
vermelidir. Bağlayıcı koşullar [İngilizce lisans metninde](../LICENSE).
Bu özel lisans hukukçu incelemesinden geçmedi.
