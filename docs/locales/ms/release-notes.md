## 3.23.1 — 2026-12-24

### Menyambung muat turun

Jika alamat sementara tamat tempoh, Download Engine boleh membuka semula pautan asal dan menyemak data yang telah disimpan dengan pelayan sebelum menyambung muat turun di alamat baharu. Firefox memastikan aplikasi desktop sedia sebelum menjeda muat turun.

### Keselamatan fail

Tetingkap video memaparkan laman sumber. Fail yang dikesan sebagai video oleh pelayar menggunakan sambungan fail audio atau video. Di Windows, Buka dengan… kini mengikut tetapan imbasan sebelum membuka fail. Klien MCP hanya boleh menyimpan fail dalam folder muat turun, folder kategori yang ditetapkan dan subfoldernya.

### Baris gilir dan torrent

Aplikasi masih boleh dibuka jika satu rekod muat turun tidak dapat dibaca. Penjadual kurang kerap mengunci pangkalan data semasa melahu. Jika anda memilih fail tambahan ketika torrent hampir selesai, aplikasi menyemak fail itu sebelum menandakan torrent sebagai selesai.

## 3.23.0 — 2026-12-12

### Muat turun video

Pilih kualiti, audio dan folder dalam satu tetingkap. Aplikasi mengingati resolusi yang anda pilih semasa menambah video ke baris gilir dan menyokong senarai main HLS sehingga 8 MiB setiap satu. Pada YouTube Shorts, butang muncul selepas dua saat. Aplikasi mencuba semula jika diubah hala ke klip yang sama dan boleh mencuba pemain kedua untuk sesetengah video awam kanak-kanak.

### TikTok dalam pelayar

Jika siaran gagal dimuatkan, sambungan boleh memadankan fail MP4 dengan klip yang anda klik. Sesi pelayar dipilih secara lalai untuk fail ini. Kuki kekal dalam pelayar. Biarkan tab terbuka sehingga muat turun selesai. Ubah tetapan lalai dalam Keutamaan → Pelayar dan AI.

### Pelayar dan baris gilir

Persediaan pelayar mengesan sambungan yang dipasang dan meminta pengesahan sebelum beralih ke salinan aplikasi lain. Video yang dijeda atau menunggu kekal bersambung dengan tab yang terbuka. Pemulihan pautan menyemak ubah hala dan alamat rangkaian tempatan dengan lebih ketat.

## 3.22.1 — 2026-12-04

### Sekatan rakan sebaya torrent

Dalam Keutamaan → Torrent, sekat rakan sebaya mengikut alamat IP, rangkaian, julat alamat atau negara. Anda boleh mengimport senarai sekatan IP atau pemetaan IP kepada negara daripada fail CSV tempatan. Apabila anda menyimpan peraturan, sambungan yang sepadan akan diputuskan semasa muat turun dan perkongsian fail.

### Sambung semula muat turun

Selepas muat turun dijeda atau aplikasi terhenti secara tiba-tiba, aplikasi menyemak data HTTP yang telah disimpan sebelum menambah data baharu. Segmen HLS dan DASH serta cebisan torrent yang telah disimpan turut disemak semula.

### Muat turun dan tukar format video

Untuk siaran video yang terjejas, butang muat turun dalam pelayar mencuba semula pautan siaran jika senarai fail memaparkan nama umum video.mp4. Selepas muat turun audio atau video selesai, buka penukar terus dari tetingkap tersebut untuk menyimpan fail sebagai MP3 atau WAV.

[English details](../../../CHANGELOG.md#3221--2026-12-04)

## 3.22.0 — 2026-11-26

### Tukar fail media setempat kepada MP3 atau WAV

- Buka penukar dalam menu Alat dan pilih satu atau beberapa fail audio atau video. Penukar mengambil trek audio pertama daripada setiap fail dan boleh digunakan di luar talian.
- Pilih 128, 192, 256 atau 320 kbps untuk MP3. Tetapan lalai ialah 192 kbps. WAV menggunakan PCM 16 bit tanpa pemampatan. Fail yang siap ditukar dikekalkan jika anda membatalkan kelompok tersebut.

### Muat turun dan integrasi pelayar

- Muat turun FTP, HLS dan DASH mengelakkan percubaan berulang apabila kuota data habis. Sambungan pelayar boleh memulihkan pemilihan pautan yang masih menunggu. Keluaran ini juga menambah baik pengendalian fail dan membetulkan penyahkod Vorbis dalam FFmpeg yang disertakan.

[English details](../../../CHANGELOG.md#3220--2026-11-26)

## 3.21.0 — 2026-11-20

### Semak fail yang disimpan

- Semak beberapa muat turun yang telah selesai dalam baris gilir menggunakan fail jumlah semak SHA-256. Bagi torrent yang telah selesai, anda boleh menyemak fail yang dipilih di luar talian menggunakan metadata yang disimpan.

### Sambung muat turun apabila ruang tersedia

- Muat turun yang menunggu ruang cakera memberi laluan kepada muat turun lain dalam baris gilir. Apabila ruang tersedia semula, muat turun HTTP yang diterima dalam satu respons dan dicache sepenuhnya boleh selesai disimpan walaupun kuota pemindahan telah dicapai.

### Kemas kini aplikasi desktop

- Butang halaman keluaran membuka pelayar lalai dan memaklumkan pengguna jika pelayar gagal dibuka. Binaan Windows kini turut menyokong pembungkusan MSIX.

[English details](../../../CHANGELOG.md#3210--2026-11-20)

## 3.20.1 — 2026-11-14

### Pembetulan muat turun pelayar dan antara muka

- Keserasian dipertingkat untuk lebih banyak laman penstriman dan muat turun. Permintaan yang ditolak boleh dicuba semula melalui tab pelayar yang disemak. Biarkan tab terbuka semasa memuat turun dan kemas kini aplikasi serta sambungan pelayar bersama-sama.

- Membaiki bacaan aliran besar, sambungan semula selepas jeda, dialog yang kekal terbuka selepas eksport laporan ranap dan senarai yang melompat apabila folder dibuka. Diagnostik, kebergantungan pangkalan data dan panduan turut dikemas kini.

[English details](../../../CHANGELOG.md#3201--2026-11-14)

## 3.20.0 — 2026-11-10

### Pemalam akaun pilihan

- Tiga pemalam Lua berasingan: All Debrid, Real Debrid dan Premiumize.me. Semak dan aktifkan pemalam, sambungkan akaun sendiri, jana pautan dan pilih fail sebelum memuat turun. Bukti kelayakan dilindungi dan tindakan boleh dihentikan; langganan serta had perkhidmatan masih terpakai.

- Ketiga-tiga pemalam diaktifkan secara lalai selepas pemasangan yang disemak. Tindakan hanya berjalan apabila anda memulakannya; pilihan yang dinyahaktifkan dikekalkan.

- Ketiga-tiga plugin akaun versi 1.0.1 hanya menerima pautan muat turun yang dijana melalui HTTPS. Jika versi pembangunan sudah dipasang, semak dan pasang kemas kini.

[Setup guide (English)](../../debrid-plugins.md) · [English details](../../../CHANGELOG.md#3200--2026-11-10)

## 3.19.1 — 2026-11-10

### Kemas kini pakej Linux Wayland

- Pakej Linux mengaktifkan sokongan tetingkap induk dialog asli dan lulus ujian pemilihan fail, simpan, batal dan timpa. Versi kekal 3.19.1; muat turun semula secara manual. Pakej Windows dan macOS tidak berubah.
- Laporkan pepijat di [GitHub Issues](https://github.com/JasXTD/Download-Engine/issues), bukan Reddit, supaya laporan dan pembaikan boleh dijejaki.

### Pembaikan pengesanan Dailymotion dan pratonton video

- Membaiki pengesanan video Dailymotion dan butang muat turun. Jika pautan pertama tidak boleh digunakan, aplikasi mencuba senarai main alternatif untuk video yang sama. Log diagnostik ditambah baik tanpa merekodkan data sensitif.

[English details](../../../CHANGELOG.md#3191--2026-11-10)

## 3.19.0 — 2026-11-08

### Sokongan BitTorrent v2 dan hibrid

- Sokongan torrent v2 dan hibrid dengan pengesahan SHA-256, pemilihan fail, sambung semula dan pemulihan. Sokongan v1 dan tetapan perkongsian dikekalkan.

[English details](../../../CHANGELOG.md#3190--2026-11-08)

## 3.18.1 — 2026-11-08

- Muat naik dimatikan secara lalai. Anda boleh mendayakannya dalam Keutamaan → Torrent.
- **Benarkan sambungan masuk?** Rakan lain boleh menyambung ke aplikasi ini. Ini meningkatkan pendedahan rangkaian. Tetapan tembok api dan penghala anda kekal sama.
- **Dayakan UPnP?** Penghala anda akan diminta untuk memajukan port TCP torrent semasa torrent berjalan. Rakan lain kemudian mungkin dapat mencapai aplikasi ini dari internet. Simpan Keutamaan untuk menggunakan perubahan ini.

[English details](../../../CHANGELOG.md#3181--2026-11-08)

## 3.18.0 — 2026-11-08

### VPN / antara muka rangkaian

- Ikat torrent pada satu alamat antara muka. Pemindahan berhenti jika alamat itu hilang; muat turun lain mengekalkan tetapannya.
- DNS juga menggunakan antara muka ini. Gunakan versi IP yang sama dengan alamat terpilih. Pemetaan port penghala dimatikan semasa diikat.
- TCP / uTP · Disulitkan / Teks biasa

[English details](../../../CHANGELOG.md#3180--2026-11-08)

## 3.17.0 — 2026-11-08

### Penyulitan rakan, uTP dan benih web

Menambah pilihan penyulitan rakan MSE/PE, sambungan uTP dan benih web HTTP/HTTPS. Ketiga-tiganya dimatikan secara lalai dan boleh dihidupkan dalam keutamaan torrent. Setiap bahagian disahkan dan sumber disimpan untuk menyambung semula selepas aplikasi dimulakan semula. Jeda, sambung semula dan henti semua kini lebih dipercayai. Penyulitan tidak menyembunyikan alamat IP anda.

[English details](../../../CHANGELOG.md#3170--2026-11-08)

## 3.16.1 — 2026-11-08

### Pembaikan tetapan dan kawalan

Tetapan sambungan kini menyimpan teks kosong dan semua medan dalam satu transaksi, serta mengekalkan suntingan yang belum disimpan apabila bertukar sambungan. Butang Simpan kekal kelihatan dalam tetingkap kecil; kemas kini memuatkan semula nilai lalai. Menu Henti untuk torrent yang sedang dikongsi dan paparan had kelajuan telah dibaiki. Penulisan kemajuan berulang dikurangkan. Teks Eksport laporan, perlindungan sistem dan lokasi tetapan kemas kini turut diperbetulkan.

[English details](../../../CHANGELOG.md#3161--2026-11-08)

## 3.16.0 — 2026-11-07

### Sambungan permulaan Lua dan kawalan kebenaran

Lima sambungan Lua disertakan: fail awam Internet Archive, fail asal Wikimedia Commons, aset keluaran GitHub, pengisihan fail siap mengikut jenis, serta pemberitahuan giliran selesai dengan pilihan memulakan giliran seterusnya. Pilih melalui Extensions → Examples dan semak kebenaran sebelum memasang; sambungan tidak berjalan hanya kerana disertakan. Halaman kosong, semakan pemasangan, kebenaran setiap tugas dan kawalan akses fail selepas pemasangan diperjelas. Panduan menulis sambungan pertama turut ditambah.

Semakan yang lapuk ditolak jika pakej berubah. ID contoh terpelihara memerlukan fail yang sama tepat dengan salinan disertakan, dan metadata menolak aksara kawalan yang mengelirukan. Penemuan kekal dalam folder plugins aplikasi. Terjemahan laporan ranap dan UI dilengkapkan, pengesanan teks terjemahan diperbaiki, bahasa Romansh diseragamkan, nota keluaran lama dipulihkan, dan pakej macOS/Linux menyertakan panduan serta imej yang dipautkan untuk bacaan luar talian.

[English details](../../../CHANGELOG.md#3160--2026-11-07)

## 3.15.0 — 2026-11-06

### Teras pembekal Lua dan sari kata ASS

HTTP Lua kini menyokong HEAD, PUT, PATCH, DELETE dan OPTIONS, badan binari dengan had saiz serta sesi yang dibekalkan secara nyata dan terikat pada satu asal. Kelayakan kekal disulitkan di luar penyelesai, tidak disimpan dalam pelan dan tidak dihantar kepada pemproses luar talian. Pelan media menerima saiz segmen yang belum diketahui; lua_stream memproses blok terhad dengan titik semak yang disahkan untuk Jeda, Sambung, Henti dan pemulihan.

Ditambah import kelayakan binari/RSA yang dilindungi sistem operasi, bait rawak, SHA-1/SHA-256, HMAC, tandatangan dan penyahsulitan RSA serta penyahsulitan blok AES. Sari kata ASS mengekalkan gaya dan arahan gaya sebaris dalam MKV, manakala MP4 menukarkannya kepada sari kata teks. Ciri kelayakan dan media baharu memerlukan aplikasi yang menyokong versi penulis profil 9; format titik semak sedia ada kekal serasi.

Makmal pengarang CENC luar talian menggunakan Lua untuk menghuraikan subset terhad penyulitan sampel AVC/AAC, pertukaran lesen bertandatangan sintetik, penyerahan kunci dan penggabungan trek yang dinyahsulit dengan sari kata ASS. Pengesahan laman, format lesen dan penghurai bekas media kekal dalam Lua. Ujian menggunakan data janaan tanpa perkhidmatan atau akaun sebenar; ini bukan pelaksanaan CENC yang lengkap.

### Perkongsian dan carian torrent

Perkongsian torrent yang telah selesai kini berhenti sendiri pada nisbah 2.0 atau selepas seminggu, mengikut mana yang dicapai dahulu. Ciri ini dihidupkan secara lalai, termasuk untuk profil sedia ada; kedua-dua had boleh diubah atau dimatikan dalam Keutamaan → Torrent. Muat naik semasa memuat turun turut dikira dalam nisbah. Tetingkap status menunjukkan nisbah, dan torrent yang dihentikan oleh had mengekalkan failnya serta menawarkan Kongsi semula dalam menunya.

Pautan magnet tanpa penjejak tidak lagi ditolak begitu sahaja. Tetingkap Tambah muat turun menerangkan bahawa carian DHT membolehkan komputer lain melihat torrent yang anda mahu dan alamat IP anda, dan hanya mencari selepas anda mengklik Cari dalam DHT. Komputer anda hanya diumumkan sebagai rakan setelah senarai fail yang disemak menunjukkan torrent awam. Torrent peribadi menghentikan carian, dan carian tamat selepas 10 minit. Pautan daripada pelayar, papan klip atau Explorer tidak sekali-kali mencari dengan sendirinya.

Baharu: Sediakan penghala saya (UPnP), dimatikan secara lalai seperti sambungan masuk yang diperlukannya. Ia hanya berhubung dengan get laluan lalai rangkaian peribadi, meminta satu peraturan pemajuan yang sah selama sejam pada satu masa dan hanya membuang peraturannya sendiri; macOS melaporkannya sebagai tidak tersedia. Rakan dan nod DHT yang ditemui pada port perkhidmatan lain (di bawah 1024, serta port seperti SIP 5060) tidak pernah dihubungi. Muat turun yang berhenti atas sebab DHT kini memaparkan sebabnya dalam bahasa yang dipilih.

[English details](../../../CHANGELOG.md#3150--2026-11-06)

## 3.10.2 — 2026-11-04

### Laporan ranap setempat

Bantuan dan Log kini menyediakan laporan Rust panic dan penutupan tidak normal untuk disemak, disalin atau dieksport. Tiada muat naik automatik; kata laluan, URL muat turun, laluan peribadi dan dump memori tidak disertakan.

[English details](../../../CHANGELOG.md#3102--2026-11-04)

## 3.10.1 — 2026-11-04

### Keselamatan dan kebolehpercayaan

Had sumber penemuan rakan torrent, pembatalan dan penapisan alamat rangkaian ditambah baik. Storan kelayakan macOS dan Linux dikemas kini dengan mengekalkan log masuk sedia ada, dan penyimpanan folder torrent tidak lagi menimpa destinasi yang telah wujud.

[English details](../../../CHANGELOG.md#3101--2026-11-04)

## 3.10.0 — 2026-11-03

### macOS dan Linux

Pakej asli untuk Mac Apple Silicon dan Intel serta arkib Linux x64 menggunakan antara muka dan enjin muat turun yang sama seperti Windows. FFmpeg, sumber dan lesennya disertakan, bersama dialog asli dan stor kelayakan sistem operasi. Pakej Mac ditandatangani ad hoc, tanpa notarisasi Apple. Rujuk panduan untuk keperluan dan had ujian.

[Guide / English](../../cross-platform.md)

## 3.9.0 — 2026-11-01

### Aliran kerja torrent

Sokongan pautan magnet pelayar, seret dan lepas fail torrent serta cadangan papan klip. Perkongsian selepas selesai dan sambungan masuk ialah pilihan berasingan yang dimatikan secara lalai. Imbas torrent berbilang fail, pindah atau namakan semula folder; Hentikan semua turut menghentikan perkongsian.

[Guide / English](../../user-guide.md#download-torrents)

## 3.8.0 — 2026-11-01

### Buka torrent dari Windows

Buka fail .torrent dari Explorer atau pautan magnet dari pelayar untuk disemak. Pendaftaran Windows adalah pilihan, mengekalkan aplikasi lalai dan menyimpan semakan tertunda selepas mula semula. Perlindungan keselamatan torrent diperkukuh; magnet tanpa metadata dalam cache memerlukan penjejak, jika tidak gunakan fail .torrent. Ujian regresi ditambah untuk perlindungan konflik nama fail sedia ada.

## 3.7.0 — 2026-11-01

### Muat turun torrent

Muat turun torrent dan pautan magnet dengan pilihan fail, jeda, sambung semula dan pemulihan kemajuan yang disahkan. Torrent dimatikan secara lalai; aktifkan dan kawal muat naik dalam Keutamaan. Proksi menjeda torrent, dan muat naik berhenti apabila selesai. Termasuk pembaikan 3.6.1 dan pembantu torrent dalam pakej pemasangan.

### Penyepaduan keluaran

Panduan, README, laman web dan semakan pemasang telah dikemas kini. Selepas torrent pertama ditambah, profil memerlukan versi 3.7.0 atau lebih baharu supaya versi lama tidak mengubah tugas torrent. Mengaktifkan ciri sahaja tidak menaik taraf profil.

## 3.6.1 — 2026-10-31

### Pengurangan kebergantungan dan kelulusan sambungan

Penguncian fail terbina dalam Rust menggantikan fs2 dan membuang kebergantungan winapi lama, sambil mengekalkan tingkah laku kunci dan masa menunggu. Kemas kini sambungan yang menambah tugas, termasuk menggantikan ID tugas, kini memerlukan kelulusan walaupun sambungan dimatikan.

## 3.6.0 — 2026-10-31

### Sambungan

Halaman Sambungan baharu menggantikan Skrip, dengan tab Dipasang, Skrip, Peraturan dan Sejarah pelaksanaan. Sambungan ialah satu fail .de-extension.json yang menggabungkan pembaca laman, penyedia muat turun dan tugas automasi. Pasang daripada fail setempat sahaja; penerbit tidak disahkan. Semakan menunjukkan perkara yang boleh dilakukannya, sambungan bermula dalam keadaan dimatikan, dan kemas kini mesti meminta kebenaran sebelum mendapat akses baharu. Akses webnya terhad kepada hos yang diisytiharkan. Selepas sambungan pertama dipasang, versi lama tidak boleh menulis profil ini.

## 3.5.2 — 2026-10-30

### Semak kemas kini semasa pelancaran

Diaktifkan secara lalai dan menyemak sekali setiap kali aplikasi dibuka. Versi baharu menawarkan pilihan kemas kini atau kemudian. Ralat luar talian tidak membuka dialog. Boleh dimatikan dalam Keutamaan. Muat turun dan pasang kemas kini dari halaman keluaran GitHub rasmi.

## 3.5.1 — 2026-10-29

### Keselamatan penyedia Lua

- Resolve/refresh dan transform/finish berjalan dalam proses pekerja dengan keupayaan berasingan. Pemproses tidak menerima `xd.fetch`, termasuk semasa memuatkan kod. Gunakan `xd.phase` untuk pemulaan mengikut fasa; pemboleh ubah setempat resolver tidak dipindahkan.
- Pelan tersimpan hanya menyimpan saiz, hash dan identiti transformasi. URL yang diperoleh diperbaharui apabila diperlukan; salinan kod tugas dilindungi oleh DPAPI pengguna Windows semasa. Peningkatan tugas lama berlaku secara atomik, mengekalkan ikatan titik semak dan menyekat penulis versi lama.
- `xd.key` dan `scripts protect-key`, yang membaca kunci daripada stdin yang dialihkan, menyediakan pemegang kunci AES legap yang terikat kepada penyedia. Kunci peribadi tidak perlu dimasukkan dalam kod atau eksport. Sandaran lama dan literal kunci sedia ada dalam pustaka tidak dipadamkan; lihat `docs/lua-providers.md`.

### Kosongkan sejarah

Mengosongkan sejarah yang selesai kini meminta pengesahan dan memaparkan baris gilir serta jumlahnya. Batal atau tutup untuk mengekalkan sejarah. Fail yang dimuat turun dikekalkan.

## 3.5.0 — 2026-10-29

### Lua Provider API 1

Penyedia muat turun Lua kini boleh menentukan sumber, memproses bait dan mengesahkan hash dengan kawalan jeda/sambung biasa. Setiap muat turun menyimpan semakan skripnya. Contoh diuji dengan fail terenkripsi yang dijana secara setempat sahaja. Selepas penyedia disimpan, versi lama tidak boleh menulis profil ini.

## 3.4.1 — 2026-10-29

Senarai muat turun mengurangkan penyalinan dan kerja carian berulang untuk baris gilir besar. Tetingkap kecil memberi lebih ruang kepada nama fail. Mulakan atau jeda baris gilir di sebelah statusnya; memulakannya mengatasi jadual. Tuding pada status untuk penjelasan cubaan semula dan ralat. Pemindahan, pengesahan dan format sambung semula tidak berubah.

## 3.4.0 — 2026-10-29

### Koleksi tema

Keutamaan → Penampilan → Tersuai menyediakan Neon Courier, Reactor Night, Aurora dan Moonveil. Laraskan latar dan warna aksen atau import PNG/JPEG. Simpan mengekalkan pratonton; Batal memulihkan tema asal. Imej kekal setempat, dengan had saiz dan pemuatan latar.

### Penambahbaikan profil dan kawalan

Termasuk perlindungan versi profil dan kawalan akses MCP.

## 3.3.3 — 2026-10-28

### Penambahbaikan antara muka

Editor dan skrip yang dimuatkan kini mempunyai tab berasingan. Cari atau cipta skrip dalam pustaka, dan buka editor penuh dari pengepala editor Lua atau PowerShell. Simpan, Jalankan/Hentikan dan log pilihan kekal bersama kod. Arahan fail berada dalam menu tindakan editor. Pertukaran paparan mengekalkan kod yang belum disimpan, tetapan dan kedudukan kursor.

### Tindakan muat turun lebih responsif

Kemas kini baris gilir dan status, permintaan video pelayar serta penambahan muat turun diproses di latar belakang supaya storan perlahan tidak menyekat klik. Dialog menunjukkan kemajuan, menghalang penghantaran berganda dan mengekalkan draf jika simpanan gagal. Folder dibuka di latar belakang dan hasil kemas kini lama tidak menggantikan pilihan baris gilir baharu.
