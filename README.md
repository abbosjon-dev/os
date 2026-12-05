# Zamin OS

**Dasturçi:** Abbosjon Dev · **Veb-sayt:** [zamin.app](https://zamin.app) · **Email:** [info@zamin.app](mailto:info@zamin.app)

Rust tilida **noldan** yozilayotgan, **ARM64 (AArch64)** protsessorlari uçun operatsion tizim.
Öz ğoyalarimiz asosida: toza dizayn, mikroyadroga yaqin arxitektura, silliq interfeys. Boşqa tizimlardan kod, nom yoki dizayn köçirilmaydi.

**Asosiy qoida:** heç qanday taşqi crate yoki boşqa OS kodi işlatilmaydi — `Cargo.toml` dagi
`[dependencies]` böş. Faqat Rust kompilyatori va `core` kutubxonasi.

## Ekran koʻrinişi

![Zamin OS ish stoli](docs/desktop.png)

To'liq grafik ish stoli (virtio-gpu): yuqori menyu paneli, rangli dok, va oʻng
tomonda vidjetlar — ob-havo, kalendar, musiqa pleeri va tizim halqalari
(CPU/RAM/Disk). Fon rasmi OS ning **öz JPEG dekoderi** bilan chiziladi.

![Bir neçta oyna](docs/showcase.png)

### Menyular va interaktiv vidjetlar

![Menyular va vidjetlar](docs/menus.png)

- **Ilovalar / Joylar / Tizim** — oçiladigan menyular (siçqon ostidagi band ajratiladi,
  Esc yopadi). *Joylar* uy papkalarini Fayllar oynasida oçadi; *Tizim* — haqida,
  sozlamalar, **qayta yuklaş** va **öçiriş** (avval diskka saqlanadi).
- **Kalendar** — ‹ › bilan oylar almaşadi (sarlavhani bosiş — bugungi oyga qaytiş).
- **Pleer** — haqiqiy kuyni (MP3, öz dekoderimiz) chaladi: ijro/pauza, boşiga, progress.
- **Tizim halqalari haqiqiy:** CPU — rejalaştiruvçi har uzilişda band/böş vazifani
  sanaydi; RAM — fizik sahifalar; Disk — ZaminFS band bloklari.

### Oyna boshqaruvi

![Yashiriş, ölçam va qaytariş](docs/window-controls.png)

- 🔴 **yopiş**, 🟡 **dokka yashiriş**, 🟢 **butun ekranga kattalashtiriş** (yana bosilsa —
  oldingi ölçam). Siçqon tugmalar ustida bölganda macOS kabi `× − +` belgilari chiqadi.
- Sarlavhadan sudrab **siljitiş**, öng-pastki burçakdan sudrab **ölçamni özgartiriş**
  (mazmun — Fayllar grid, terminal satrlari, rasm — yangi ölçamga moslaşadi).
- Dokdagi ikona: ilova oçiq bölsa (yashirilgan ham) — oynani old planga qaytaradi,
  bölmasa — yangi oçadi. Ostidagi nuqta oçiq ilovani bildiradi.

### Ish stoli ikonalari va animatsiyalar

<img src="docs/desktop-icons.png" width="160" align="left" style="margin-right:12px">

Ish stolining çap tomonida uy papkalari (Hujjatlar, Yuklamalar, Musiqa, Rasmlar,
Videolar) ikonalari: **bir marta bosiş — tanlaş**, **ikki marta — Fayllarda oçiş**.

Oynalar **animatsiya** bilan: yangi oyna dok ikonasidan kattalaşib çiqadi, yashirilganda
dokka "uçib" kiradi, kattalaştiriş/qaytariş silliq oʻtadi (easeOutCubic, 230 ms).
Quyidagi kadrlar animatsiya sekinlaştirilgan holda olingan:

<br clear="left">

![Animatsiya kadrlari](docs/animation.jpg)

### Sozlamalar: fon rasmi va asosiy rang

![Aurora fon + binafşa rang: ish stoli va qulf ekrani](docs/themes.jpg)

Sozlamalar → **Ekran**: 4 ta fon (Zamin manzarasi — foto; **Tun**, **Aurora**, **Şafaq** —
OS içida protsedural chiziladi, istalgan ekran ölçamida) va 6 ta **asosiy rang**
(menyu, qidiruv, yon panellar, tanlovlar uçun). Tanlov darhol qöllanadi, **diskka
saqlanadi** (`fon=`, `rang=`) va qayta yuklaşdan keyin ham — qulf ekranida ham — qoladi.

Boşqa bölimlar haqiqiy tizim maʼlumotini körsatadi: **Tarmoq** (rejim, IP/prefiks,
şlyuz, DNS, MAC), **Övoz** (qurilma va dekoderlar), **Foydalanuvçilar**, **Xavfsizlik**
(W^X, PAN, KASLR, disk şifrlaş…), **Umumiy** (versiya, xotira, ish vaqti).

<img src="docs/settings-network.png" width="480">

**Tarmoq: DHCP yoki statik IPv4.** Sozlamalar → **Tarmoq** bölimida almaştirgiç bor:
**Avtomatik (DHCP)** yoki **Qölda**. Qölda rejimida 4 ta maydon — **IP manzil**, **Niqob**,
**Şlyuz**, **DNS** (Tab — keyingi maydon, Shift+Tab — oldingi, Enter — keyingi/qöllaş,
Esc — maydondan çiqiş; klaviatura faqat maydon fokusda bölganda yutiladi). Niqob
`255.255.255.0`, `/24` yoki `24` körinişida; IP maydoniga `10.0.2.15/24` yozilsa va niqob
böş bölsa — niqob prefiksdan olinadi. **Qöllaş** tugmasi manzillarni tekşiradi (notöğri
oktet, uzluksiz bölmagan niqob, `0.0.0.0`, tarmoq/broadcast manzili — tuşunarli xato matni
bilan rad etiladi), darhol qöllaydi (ARP keşi tozalanadi), **diskka saqlaydi**
(`tarmoq=statik`, `tarmoq_ip=`, `tarmoq_niqob=`, `tarmoq_shlyuz=`, `tarmoq_dns=`) va fonda
şlyuzga ping hamda DNS sörovi bilan ulanişni tekşiradi (natija jurnalda). Keyingi
yuklanişda statik rejimda **DHCP sörovi umuman yuborilmaydi** — VPS da DHCP işlamasa ham
(Netcup panelidagi IP va şlyuz bilan) tizim tarmoqqa ulanadi. Şlyuz IP bilan bir tarmoqda
bölmasa ham (niqob `/32` yoki boşqa tarmoq) qabul qilinadi — ARP to'g'ridan-to'g'ri şlyuzga
yuboriladi. **Avtomatik (DHCP)** ga qaytilsa — saqlanadi va DHCP darhol qayta söraladi.

**IPv6: SLAAC yoki statik /64 (Netcup).** Şu bölimdagi uçinçi qator — **IPv6 manzil/prefiks**
va **IPv6 şlyuz** (ikkala rejimda ham tahrirlanadi; o'n oltilik raqamlar va `:` qabul
qilinadi). Ikkalasi böş bölsa — **SLAAC**: router e'loni (RA) dagi prefiks + MAC dan EUI-64.
Netcup ARM VPS da IPv6 /64 statik beriladi: masalan `2a03:4000:…::1/64` va şlyuz `fe80::1` →
**Qöllaş** — manzil darhol qöllanadi, diskka saqlanadi (`tarmoq6=statik`, `tarmoq6_ip=…/64`,
`tarmoq6_shlyuz=`) va fonda şlyuzga ICMPv6 ping yuboriladi (jurnal: `IPv6: ping fe80::1 —
javob N ms`). Pastdagi jadvalda IPv4 va IPv6 holati (global manzil yoki link-local, şlyuz).

**Övoz balandligi va övozsiz rejim.** Sozlamalar → **Övoz** bölimida sudraladigan
slayder (0–100 %, foiz körsatkiçi bilan) va **"Övozsiz"** tugmasi bor. Daraja global:
musiqa pleeri, brauzerdagi `<audio>` va ish stolidagi pleer vidjeti — barçasi
virtio-sound ga yuborilişidan oldin PCM namunalarini şu darajaga köpaytiradi
(Q16 fixed-point, yaxlitlab, i16 çegarasida qirqiladi). Daraja har bir davr (period)
uçun qayta öqiladi, şuning uçun ijro paytida ham darhol eşitiladi. Yuqori menyu
panelida karnay belgisi bor (daraja böyiça 1–3 tölqin; övozsiz bölsa ustidan qizil
çiziq) — unga bosiş **Zamin paneli**ni oçadi (pastga qarang). Sozlama diskka saqlanadi
(`ovoz=`, `ovozsiz=`) va qayta yuklaşda tiklanadi. Self-test: `[ok] övoz balandligi`
(100 % da özgarmaydi, 50 % da ±1 aniqlikda yarmi, 0 % va övozsizda nol, toşiş yöq).

<img src="docs/settings-sound.png" width="480">

**Foydalanuvçilar: parolni özgartiriş va yangi hisob.** Sozlamalar → **Foydalanuvçilar**
bölimida joriy foydalanuvçi qatorida **"Parolni özgartiriş"** tugmasi bor. Dialogda eski
parol, yangi parol va takrori (yulduzça bilan) teriladi; `Tab` / `Shift+Tab` — maydonlar
orasida, `Enter` — keyingi maydon / tasdiq, `Esc` — bekor. Eski parol `accounts::verify`
bilan tekşiriladi, keyin `set_password` disk kalitini (`master_key()`) yangi parol bilan
qayta öraydi va hisoblar birinçi sozlaşdagi yöl bilan diskka saqlanadi — fayllar qayta
şifrlanmaydi. Xatolar dialogda matn bilan çiqadi: *"Eski parol notöğri"*, *"Parollar mos
emas"*, *"Juda qisqa (<4)"*. Administrator uçun röyxat ostida **"+ Foydalanuvçi qöşiş"**:
töliq ism, login (ismdan `suggest_username` bilan avtomatik töldiriladi, qölda
özgartirilsa — saqlanadi; `valid_username` bilan tekşiriladi, band login rad etiladi) va
parol. Natijada hisob (keyingi uid, uy papkasi bilan) yaratiladi va bildirişnoma çiqadi.
Oddiy foydalanuvçiga bu tugma körsatilmaydi. Mantiq sof funksiyalarda:
`accounts::validate_password_change(eski_töğrimi, yangi, takror)` va
`validate_new_user(ism, login, parol)`; yuklanişda `[ok] hisob sozlamalari` ularni,
`set_password` dan keyin yangi parol ötişini va eskisi ötmasligini (disk kaliti
özgarmasligini ham), notöğri loginlar rad etilişini tekşiradi.

<img src="docs/settings-users.png" width="480">

### Kontekst menyulari va öz rasmingiz fonda

![Kontekst menyulari](docs/context-menus.jpg)

Siçqonning **öng tugmasi**:
- **Fayllarda rasm ustida** — Oçiş, **Fon qilib qöyiş**, Öçiriş; papka ustida — Oçiş, Öçiriş;
  boʻş joyda — Yangi papka, Yangilaş.
- **Ish stolida** — Fon rasmini almaştiriş… (Sozlamalar → Ekran), Yangi papka, Terminal,
  Sozlamalar; ish stoli ikonasi ustida — Oçiş.

Tanlangan rasm ekranni toʻliq qoplaydigan qilib kesiladi ("cover"), yöli diskka
saqlanadi (`fon_yol=`) va Sozlamalarda 5-variant — **"Sizning rasmingiz"** bölib çiqadi.
(Qulf ekranida — foydalanuvçi fayllari hali şifrlangan bölgani uçun — asosiy foto
körsatiladi.) Rasm eskizlari keşlanadi: papka qayta yuklanganda qayta dekodlanmaydi.

### Fayl boshqaruvi va Savat

![Fayllar va Savat](docs/file-manager.png)

- **Bir marta bosiş — tanlaş, ikki marta — oçiş**; strelkalar bilan yuriş, `Enter` — oçiş,
  `Backspace` — ota papka.
- **`F2` (yoki öng tugma → Nomini özgartiriş)** — joyida tahrirlanadigan nom maydoni
  (`Enter` — saqlaş, `Esc` — bekor). Fayl tizimida yangi `fs::rename` — maʼlumot
  nusxalanmaydi, tugun yangi joyga ulanadi.
- **Nusxa olish / Kesiş / Joylaş** — `Alt+C`, `Alt+X`, `Alt+V` yoki kontekst menyusi;
  papkalar içidagilari bilan nusxalanadi, band nom bölsa `nom (2).txt`.
- **Haqiqiy Savat** — `Delete` yoki "Savatga tashlaş": fayl `~/.Savat` ga köçadi, asl
  joyi `~/.Savat/.joylar` indeksida saqlanadi. Savat oynasida **Tiklaş** (asl joyiga,
  papka yöq bölsa — uyga) va **Böşatiş**; dokdagi savat töla bölsa — qogʻozlar körinadi.
  Nuqta bilan boşlanadigan yaşirin fayllar körsatilmaydi.

![Fayllar: röyxat körinişi](docs/apps/files-list.png)

- **Grid / Röyxat almaştirgiçi** (asboblar qatorining öng tomonida). Röyxat körinişida
  kiçik ikona (rasmlar uçun eskiz), **Nom**, **Hajm** (`B` / `KB` / `MB` / `GB`, papka uçun
  `—`), **Özgartirilgan** sana (fayl tizimidagi `mtime`, mahalliy vaqtda — standart Toşkent,
  UTC+5) va **Tur** (Papka, Rasm, Matn, Övoz, Video, Arxiv, Dastur yoki `KENGAYTMA fayl`).
- **Ustun sarlavhasini bosiş** — şu ustun böyiça saralaydi, yana bosiş — tartibni teskari
  qiladi (`▲` / `▼` belgisi). Papkalar doim yuqorida turadi, teng qiymatlar nom böyiça.
  Saralaş özgarganda tanlangan element nom böyiça saqlanib qoladi.
- Tanlaş, ikki marta bosiş, strelkalar, `Enter`, `F2`, `Delete`, sudrab tashlaş (papka
  qatoriga) va kontekst menyusi röyxatda ham xuddi griddagidek işlaydi.
- Tanlangan körinış va saralaş `~/.zamin/files` ga saqlanadi
  (`view=list sort=size desc=1`) — qayta yuklanişdan keyin ham qoladi.
- Mantiq sof funksiyalarda: `sort_entries(entries, key, desc)` va `human_size(u64)`;
  yuklanişda `[ok] fayllar saralaş` self-testi nom/hajm/sana böyiça teskari tartibni,
  papkalar birinçi turişini va `human_size(0 / 1023 / 1024 / 5 MB)` ni tekşiradi.

![Fayllar: tezkor filtr va yöl bölaklari](docs/apps/files-filter.png)

- **Bosiladigan yöl bölaklari (breadcrumb)** — asboblar qatorida matnli yöl örniga
  `Uy › Hujjatlar › Loyiha`; har bölak bosilsa öşa papkaga ötiladi (joriy — oxirgisi
  ajratib körsatiladi). Sig'masa boşidagi bölaklar bitta `…` ga qisqaradi (u yaşirilgan
  eng yaqin papkaga olib boradi), oxirgi bölak doim qoladi.
- **Tezkor filtr** — Fayllar oynasi fokusda bölib harf yozilsa yoki `Alt+F` bosilsa,
  öng yuqorida filtr maydoni oçiladi (`topildi/jami` hisobçisi bilan). Joriy papka
  elementlari nomida katta-kiçik harfni farqlamasdan qidiriladi (ö/ğ/ş/ç va kirill ham);
  grid va röyxat körinişi ikkalasi ham filtrlanadi, nomning mos qismi sariq bilan
  belgilanadi. `Backspace` — oxirgi harfni öçiradi (böş so'rovda — yopadi), `Esc` — filtrni
  yopadi (tanlangan element saqlanadi), papka almaşsa filtr tozalanadi. Tanlaş, strelkalar,
  `Enter`, `F2`, `Delete` filtrlangan röyxatdagi aynan körinib turgan element bilan işlaydi.
- Mantiq sof funksiyalarda: `filter_entries(nomlar, so'rov) -> Vec<usize>`, `match_span` va
  `crumbs(yöl, max_eni) -> Vec<(nom, yöl)>`; yuklanişda `[ok] fayllar filtr` "ÖY" so'rovi
  `öy.txt` va `Uy_öyi` ni topişini, böş so'rov hammasini qaytarişini, kirill/ş/ç/ğ
  qidiruvini, `crumbs("~/Hujjatlar/a/b")` yöllarini va tor enda `…` qisqartirişini tekşiradi.

### Fayllar: Xususiyatlar oynasi (hajm, egasi, ruxsatlar)

![Fayllar: Xususiyatlar oynasi](docs/fayl-xususiyat.png)

- Fayl yoki papka ustida öng tugma → **Xususiyatlar** (böş joyda — joriy papka), yoki
  Fayllar oynasida `Alt+I` (tanlangan element, tanlanmagan bölsa — joriy papka).
- Oynada: nomi, töliq yöli, turi, hajmi (papka uçun — içidagi barça fayllar hajmining
  **rekursiv yiğindisi** va `N fayl, M papka`), egasi (login va uid; tizim fayllari
  belgilanadi), yaratilgan va özgartirilgan vaqt — mahalliy vaqtda (standart Toşkent, `UTC+5`).
- **Ruxsatlar** — `rw-r--r--  (644)` qatori va 3×3 belgilaş katakçalari (Egasi / Guruh /
  Boşqalar × Öqiş / Yoziş / Bajariş). Katakça bosilsa bit almaşadi va `fs::chmod_as` orqali
  darhol saqlanadi.
- Ruxsatni **faqat egasi yoki administrator** özgartiradi (qaror `security::may_chmod` da;
  tizim fayllari — heç kim). Huquq bölmasa katakçalar xira (faol emas), pastda izoh turadi
  va bosilganda "Ruxsat yöq" bildirişnomasi çiqadi.
- Matnlar uç tilda (`i18n::msg::PROP_*`). Yuklanişda `[ok] Xususiyatlar` `/tmp` da sinov
  papkasi yaratib hajm yiğindisini (350 B, 2 fayl, 1 papka), `mode_string` formatini
  (`rw-r--r--`, `rwxr-xr-x`, sticky `t`), begona foydalanuvçiga rad (ruxsat özgarmaydi) va
  admin özgartirişini tekşiradi.

### Brauzer: veb moslik jadvali (HTML / CSS / JavaScript)

Brauzer dvigatellari (HTML tahlilchi, CSS kaskad va joylashuv, JS interpretator, RegExp)
to'liq noldan yozilgan, shuning uchun veb standartlari **bosqichma-bosqich** qo'shiladi:
har bosqichda bitta modul butunligicha, sinov sahifasi va yuklanish self-testi bilan.
Quyidagi jadval — hozirgi holat (har versiyada yangilanadi).

| Soha | Qo'llanadi | Hali yo'q |
|---|---|---|
| **HTML** | Barcha HTML5 teglari (shu jumladan `dialog`, `ruby/rt/rp`, `bdo/bdi`, `output`, `hgroup`, `search`, `datalist`, `track/param`) va eskirganlari (`center`, `font`, `marquee`, `nobr`, `xmp/listing/plaintext`, `frameset/frame`, `acronym`, `strike`, `tt`, `dir`), maxsus elementlar (**`customElements.define`**, hayot sikli qayta chaqiruvlari), **`<template>`**, **shadow DOM va `<slot>`** (uslub izolyatsiyasi), **`<video>`** (o'z VP8 dekoderimiz, boshqaruv paneli, Vorbis ovoz), ro'yxatlar, jadvallar (`colspan/rowspan`, `thead/tbody`), formalar, `details`, `img/picture/srcset`, `data:` URI, ichki `<svg>`, `<canvas>` 2D, `<audio>`, `iframe`, `<base>`, `meta refresh`, UTF-8 / windows-1251 / latin-1. **"Iflos" HTML**: HTML5 nazarda tutilgan yopilishlar (`<td>`, `<tr>`, `<li>`, `<dt>/<dd>`, `<p>`, sarlavhalar, `<a>`), noto'g'ri ichma-ichlik, matndagi `<`, atribut ichidagi `>`, katta harfli teglar, qo'shtirnoqsiz atributlar, nuqta-vergulsiz `&amp`, BOM | — (`<video>` ijrosi — **WebM VP8 + Vorbis**, AVI MJPEG; `<template>`, custom elements, shadow DOM, `<slot>`, `marquee` harakati endi qo'llanadi) |
| **CSS tanlagichlar** | teg, `.klass`, `#id`, avlod, `>` `+` `~`, `[atribut]`, `:nth-child`, `:not()`, **`:is()`, `:where()`**, **`:checked`, `:disabled/:enabled`, `:required/:optional`, `:read-only`**, `:hover`, **`:has()`**, **`:focus`, `:focus-visible`, `:focus-within`**, `::before/::after`, `@media`, `@import`, `@supports`, `@layer`, `@container` (shartlari bilan), `@scope`, `@property`, `@counter-style`, `@font-face`, `@keyframes`, **`:active`, `:target`, `:empty`, `*-of-type`, `::first-letter`, `::marker`, `::placeholder`** | — (`@layer` tartibi va `::first-line` 0.0.44 da qo'shildi) |
| **CSS xossalar** | rang (`rgba`, `hsl`, `#rgba`), fon, `linear-gradient`, `box-shadow`, `border-radius`, quti modeli, `box-sizing`, `display` (block/inline/inline-block/flex/grid/none), `position` (relative/absolute/fixed/sticky), `float/clear`, `z-index`, `overflow`, `opacity`, `white-space`, `text-overflow`, `text-align`, `direction`, `line-height`, `letter-spacing`, `text-transform`, `var(--x)`, `calc()`, `px/em/rem/%/vw/vh`, `border-collapse`, `border-spacing`, `transform`, `transition`, `animation` + `@keyframes`, `flex-wrap`, `flex-flow`, `align-items`, `aspect-ratio`, `object-fit`, `text-shadow`, **`filter`** (grayscale/sepia/invert/brightness/contrast/saturate/hue-rotate/opacity/drop-shadow, rasmlarga ham), **`border-left/right/top/bottom`**, **`outline`**, **`font-family`** (monospace), **`font-variant: small-caps`**, **`text-indent`**, **`order`**, **`align-self`**, **`justify-content: space-around/evenly`**, **`repeat(auto-fill, minmax())`**, **`clip-path: circle()/inset(round)`**, **`padding`/`margin` 2–4 qiymatli**, **`background-image: url()`** (size/position/repeat), **`border-style: dashed/dotted`**, **`counter()`**, **`grid-column: span`**, **`filter: blur()`**, **`@font-face`** (TTF, WOFF, **WOFF2**, **OpenType CFF**), **`backdrop-filter`**, **`mix-blend-mode`**, **matn burilishi, `skew`, `rotateX/Y`**, **`columns`**, **`grid-row` span**, **`hwb/lab/lch/oklch/color-mix`**, **`min/max/clamp`**, **`radial/conic`** gradientlar, **`text-decoration`** uslublari, **`outline-offset`**, **`background-clip: text`**, **`line-clamp`**, `pointer-events` | — (WOFF2, CFF va `perspective` 0.0.44 da qo'shildi) |
| **JS tili** | `let/const/var`, funksiyalar (oddiy, strelkali, `async`), yopilmalar, `class` (`extends`, `super`, `static`, `get/set`, `#xususiy`), destrukturlash, standart va `...rest` parametrlar, spread (massiv, chaqiruv, obyekt), hisoblangan kalitlar, `switch`, `try/catch/finally`, shablon satrlar, `?.`, `??`, `??=`, `instanceof`, `typeof`, `await`, **generatorlar** (`function*`, `yield*`, async generatorlar, `for await`), **`Symbol`** va iterator protokoli, yorliqli `break/continue`, **`Proxy`/`Reflect`**, **`BigInt`**, **modullar** (`import/export`, `<script type=module>`, dinamik `import()`) | — |
| **JS kutubxonasi** | `Array` (map/filter/reduce/sort/find/…/`Array.from`), `String` (jumladan `match/matchAll/replace/split` RegExp bilan, `at`, `padStart`), **`RegExp`** (o'z dvigatelimiz), **`Map/Set`**, `Math`, `Date`, `JSON`, `Promise` (`then`, `async/await`), `URLSearchParams`, `encodeURIComponent`, **`Intl`** (NumberFormat, DateTimeFormat, Collator), **`WeakRef`**, **`ArrayBuffer`/typed arrays/`DataView`**, **`TextEncoder/Decoder`**, `atob/btoa`, **`structuredClone`** | — |
| **DOM va Web API** | `getElementById/querySelector(All)`, `textContent/innerHTML/innerText` (jadval qismlari ham), `style.*`, `classList`, `createElement/appendChild`, `onclick/addEventListener`, `setTimeout/setInterval`, `fetch` (GET/POST), `localStorage`, `console`, `alert`, `<canvas>` 2D, DOM daraxti (`removeChild`, `insertBefore`, `cloneNode`, `dataset`, `closest/matches`), hodisalar (`keydown`, `input`, sichqoncha, bubbling/capture, `CustomEvent`), **`XMLHttpRequest`**, **`requestAnimationFrame`**, `performance.now`, **WebSocket**, `Mutation/Resize/IntersectionObserver`, `customElements`, `attachShadow`, `HTMLMediaElement` (`play/pause/currentTime`, hodisalar) | — |

Sinov sahifasi **`zamin://js2`** — har bir yangi JS imkoniyati bajariladi va natija kutilgan
qiymat bilan solishtiriladi (14/14). Shu sahifani yozishda ikkita brauzer xatosi topilib tuzatildi:
`tbody.innerHTML` ga yozilgan `<tr>` qatorlari jadvaldan tashqarida tahlil qilinib yo'qolardi
(endi fragment jadval kontekstida tahlil qilinadi, bo'sh element ham to'ldiriladi) va
`border-collapse: collapse` e'tiborsiz qolardi (kataklar orasida bo'shliq).

![JS ES6+ sinovi: zamin://js2](docs/web-js2.png)

### Brauzer: veb komponentlar, WOFF2 / CFF shriftlar va `<video>` (`zamin://web7`)

| Komponentlar, shriftlar | `<video>` ijrosi (WebM VP8 + Vorbis) |
|---|---|
| ![Veb komponentlar va shriftlar](docs/web-web7.png) | ![Video ijrosi](docs/web-web7-video.png) |

Veb dvigatelining oxirgi bo'shliqlari to'ldirildi (0.0.44):
- **Veb komponentlar**: `<template>` (`content`, `cloneNode`, `importNode`), `customElements.define/get/whenDefined/upgrade`
  (`connectedCallback`, `attributeChangedCallback` + `observedAttributes`), `attachShadow` — shadow ildizidagi
  `<style>` faqat ichkarida amal qiladi, `<slot>` va `slot="nom"` taqsimlanadi; `<marquee>` harakatlanadi.
- **Shriftlar**: o'z **Brotli** dekompressorimiz (RFC 7932, statik lug'at, 121 transformatsiya — rasmiy
  sinov vektorlari bilan tekshirilgan), **WOFF2** (glyf/loca va hmtx transformatsiyalarini tiklash) va
  **OpenType CFF** (Type 2 charstring, subrutinlar, CID shriftlar, kubik egri chiziqlar).
- **Video**: Matroska/WebM demultipleksori (EBML, SimpleBlock/BlockGroup, Xiph/EBML lacing), noldan
  yozilgan **VP8 dekoderi** (RFC 6386: bool-dekoder, intra/inter bashorat, harakat vektorlari, DCT/WHT,
  sikl filtri) — libvpx etaloni bilan **bit-aniq**; Vorbis audio yo'li ovoz bilan sinxron ijro etiladi.
  `<video controls autoplay loop muted poster>`, `<source type>` tanlovi, boshqaruv paneli (ijro/pauza,
  jarayon chizig'i bosib qidirish, vaqt), JS: `play()` (Promise), `pause()`, `currentTime`, `duration`,
  `paused`, `ended`, `volume`, `videoWidth/Height`, `canPlayType`; hodisalar `loadedmetadata`, `play`,
  `pause`, `timeupdate`, `seeked`, `ended`. Qo'llanmagan format — poster va izoh.
- Yuklanishda self-testlar: `[ok] Veb komponentlar`, `[ok] Shrift formatlari`, `[ok] Video`.
- Keyingi tuzatishlar: shadow ildizidagi `<style>` endi elementning o'z qutisini (chegara, radius,
  padding) saqlaydi — `innerHTML`/`insertHTML` bilan qo'shilgan bloklar ota qutisi bilan almashtirilmaydi;
  bo'sh (void) elementlar `hr`, `br`, `img` endi haqiqiy DOM elementi (`querySelectorAll('hr')`, `children`);
  `@font-face` shriftida yo'q belgi (masalan, Fraunces qism-to'plamida `Ş`, `Ğ`) `?` o'rniga tizim
  shriftidan chiziladi.

### Brauzer: CSS3 — transform, animation, transition, flex-wrap (`zamin://css3`)

| transform, `text-shadow`, `@keyframes`, `position: sticky` | `flex-wrap`, `align-items`, `aspect-ratio`, `object-fit` |
|---|---|
| ![CSS3 effektlar](docs/web-css3.png) | ![CSS3 joylashuv](docs/web-css3b.png) |

CSS bir bosqichda to'ldirildi:
- **`transform`**: `translate(X/Y)` (px yoki elementning o'z o'lchamidan %), `scale(X/Y)`, `rotate`
  (`deg/rad/turn/grad`), `matrix()`; alohida `translate:`/`scale:`/`rotate:` xossalari. Joylashuvdan
  keyin qo'llanadi (qo'shnilar surilmaydi, xuddi brauzerlardagidek); burilgan quti ko'pburchak bo'lib chiziladi.
- **`@keyframes` + `animation`**: `from/to/%` kadrlari, `opacity`, `transform`, `color`, `background`;
  davomiylik, kutish, takrorlar (`infinite`), `alternate/reverse`, `forwards/backwards/both`,
  `paused`, kadr ichida `animation-timing-function`. Vaqt funksiyalari: `ease`, `linear`, `ease-in/out`,
  `cubic-bezier()`, `steps()`. Animatsiya bor sahifa ~30 kadr/s qayta chiziladi, bo'lmasa — chizilmaydi.
- **`transition`**: `:hover` yoki `classList` o'zgarganda transform, opacity, rang va fon joriy
  holatdan yangisiga silliq o'tadi (yarim yo'lda qaytsa — o'sha joydan).
- **`position: sticky`**: ko'rish maydoni tepasiga yopishadi, ota element chegarasidan chiqmaydi.
- **`flex-wrap`/`flex-flow`**: bolalar o'z kengligida, sig'maganlari keyingi qatorga; **`align-items`**
  (`center`, `flex-end`); flex ichidagi `<img>` ham alohida ustun.
- **`aspect-ratio`** (bloklar va rasmlar), **`object-fit`** (`fill/contain/cover/none/scale-down`),
  **`text-shadow`**, `@supports`/`@layer`/`@container` (ichki qoidalar), `@font-face` xatosiz o'tkaziladi.
- Yuklanishda `[ok] CSS3` self-testi (21 holat): tahlil, kadrlar orasidagi qiymat, wrap, markazlash, nisbat.

### Brauzer: CSS — filter, `:is/:where`, chegaralar, `order`, auto-fill grid (`zamin://css4`)

| `filter` (rasm va qutilar), `drop-shadow`, `clip-path`, `border-left` | `:is/:where/:checked`, `text-indent`, `order`, `space-evenly`, auto-fill |
|---|---|
| ![CSS filter](docs/web-css4.png) | ![CSS selektorlar va tartib](docs/web-css4b.png) |

- **`filter`**: `grayscale`, `sepia`, `invert`, `brightness`, `contrast`, `saturate`, `hue-rotate`,
  `opacity` (W3C rang matritsalari) — matn, fon, chegara, gradient va **rasm piksellariga**;
  `drop-shadow()` — soya sifatida.
- **Selektorlar**: `:is()`/`:matches()` (eng yuqori specificity), `:where()` (specificity 0),
  forma holatlari `:checked`, `:disabled/:enabled`, `:required/:optional`, `:read-only/:read-write`.
- **Chegaralar**: `border-left/right/top/bottom` (faqat shu tomon chiziladi, masalan iqtibos chizig'i),
  `outline` (joylashuvga ta'sir qilmaydi), `clip-path: circle()/inset(… round R)`.
- **Matn**: `font-family` (monospace oilalari — mono shrift), `font-variant: small-caps`, `text-indent`.
- **Flex/grid**: `order`, `align-self`, `justify-content: space-around/space-evenly`,
  `grid-template-columns: repeat(auto-fill|auto-fit, minmax(160px, 1fr))` — ustunlar soni eniga qarab.
- Yuklanishda `[ok] CSS to'liq` self-testi (18 holat).

### Brauzer: CSS — quti modeli, fon rasmi, hisoblagichlar, `:has()` (`zamin://css5`)

| `padding V H`, `margin`, `background-image` (repeat / cover) | `dashed/dotted`, `counter()`, grid `span` | `:has(img)`, `:focus-within`, `filter: blur` |
|---|---|---|
| ![CSS quti va fon rasmi](docs/web-css5.png) | ![CSS hisoblagich va grid span](docs/web-css5-2.png) | ![CSS :has va focus](docs/web-css5-3.png) |

- **Quti modeli**: `padding: V H [B [L]]` — vertikal va gorizontal chekinish alohida
  (`padding-top/bottom/left/right` ham); `margin: V H [B [L]]`, `margin-left/right` — quti siljiydi va torayadi.
- **`background-image: url()`** (va `background` qisqa yozuvida): `background-size` (`cover`, `contain`,
  px, %), `background-position` (kalit so'zlar), `background-repeat`; rasm sahifa bilan birga yuklanadi
  (`data:` URI ham), SVG plitkalar tabiiy o'lchamida takrorlanadi.
- **`border-style: dashed / dotted`** (va `border: 2px dashed …`).
- **CSS hisoblagichlari**: `counter-reset`, `counter-increment` (qiymat bilan), `counter()` /
  `counters()` `::before/::after` ichida, uslublar (`decimal`, `upper-roman`, `lower-alpha`…).
- **Grid**: `grid-column: span N`, `grid-column: 1 / -1` (butun qator), `grid-area`.
- **Selektorlar**: `:has()` (avlod va `> bola`), `:focus`, `:focus-visible`, `:focus-within`
  (forma maydoni fokusda — konteyner foni va chegarasi o'zgaradi).
- **`filter: blur()`** rasmlarga (ikki o'tishli quti xiralashi).
- CSS deklaratsiyalari endi `;` ni qavs va qo'shtirnoq ichida bo'lmaydi (`url("data:image/svg+xml;base64,…")`).
- Yuklanishda `[ok] CSS quti` self-testi (25 holat).

### Brauzer: CSS yakuniy — selektorlar, ranglar, maket, effektlar, shriftlar, at-qoidalar (`zamin://css6`)

| `@font-face`, rang funksiyalari | Bezaklar, gradient matn, ustunlar | `outline`, `backdrop-filter`, blend |
|---|---|---|
| ![CSS yakuniy: shriftlar va ranglar](docs/web-css6.png) | ![CSS yakuniy: bezaklar](docs/web-css6-2.png) | ![CSS yakuniy: effektlar](docs/web-css6-3.png) |

| `skew`, `rotate` (matn ham), `rotateX` | At-qoidalar: `@supports`, `@container`, `@property`, `@scope`, `@counter-style` |
|---|---|
| ![CSS yakuniy: transform](docs/web-css6-4.png) | ![CSS yakuniy: at-qoidalar](docs/web-css6-5.png) |

CSS shu bosqichda yakunlandi — qolgan barcha bo'shliqlar to'ldirildi:
- **Selektorlar**: `:last-of-type`, `:only-of-type`, `:nth-last-of-type`, `:empty`, `:target`
  (URL `#fragment`), `:active`, `:placeholder-shown`; `::first-letter`, `::marker`, `::placeholder`.
- **Qiymatlar**: `hsl/hwb/lab/lch/oklab/oklch`, `color(srgb …)`, `color-mix()`, `light-dark()`,
  tizim ranglari, `currentColor`, `inherit/initial/unset/revert`; `min()`, `max()`, `clamp()`;
  `radial-gradient`, `conic-gradient`, `repeating-*`, ikki joyli to'xtashlar.
- **Maket**: `flex-basis`, `flex: none/auto`, `min/max-width/height`, `-webkit-line-clamp`,
  `columns`/`column-count`/`column-gap`, `word-break`/`overflow-wrap`, `list-style-position: inside`,
  `grid-row: span`; flex/grid konteynerning o'z foni va chegarasi.
- **Effektlar**: `text-decoration` (rang, `double/dotted/dashed/wavy`, `overline`), haqiqiy `outline`
  halqasi va `outline-offset`, `backdrop-filter: blur()`, `mix-blend-mode` (7 rejim), `skew`,
  `rotateX/Y/rotate3d` (proyeksiya), burilgan matn, `background-clip: text` (gradient matn),
  `pointer-events: none`, yarim shaffof `rgba` fon.
- **Veb shriftlar**: o'z TrueType rasterizatorimiz (`gfx::ttf` — cmap 4/12, oddiy va tarkibiy
  gliflar, silliq niqob) va WOFF 1.0 (zlib); `@font-face` (`data:`, http, ichki), `font` qisqa
  yozuvi (`italic bold 30px/1.3 Oila`).
- **At-qoidalar**: `@supports` (`not/and/or`, `selector()`, `font-format()`) haqiqatan tekshiriladi,
  `@container` shartlari (ota kengligi bo'yicha), `@media` ning yangi xususiyatlari (`aspect-ratio`,
  `device-*`, `display-mode`, `prefers-contrast`, `forced-colors`, `color-gamut`, `… or …`),
  `@scope (.a) { … }`, `@property --x { initial-value }`, `@counter-style` (cyclic, numeric,
  alphabetic, symbolic, fixed), `@import` tashqi jadvallari yuklanadi, `@layer`/`@starting-style` o'tkaziladi.
- Yuklanishda `[ok] CSS yakuniy` self-testi (71 holat).

### Brauzer: HTML bardoshi va kamdan-kam teglar (`zamin://html2`)

| Yopilmagan teglar, jadval, matndagi `<` | dialog, ruby, xmp, bdo, frameset |
|---|---|
| ![HTML bardoshi](docs/web-html2.png) | ![Kamdan-kam teglar](docs/web-html2b.png) |

Haqiqiy saytlar HTMLni ko'pincha "iflos" yozadi, brauzer esa uni xatosiz ko'rsatishi kerak. Tahlilchiga
HTML5 daraxt qurish qoidalarining asosiy qismi qo'shildi:
- **Nazarda tutilgan yopilishlar**: yangi `<td>/<th>` oldingi katakni, `<tr>` oldingi qatorni,
  `<tbody>` oldingi bo'limni, `<li>` oldingi elementni (ichki ro'yxatgacha), `<dt>/<dd>` bir-birini,
  blok teg (`div`, `ul`, `table`, `h1`…) ochiq `<p>` ni yopadi. Sarlavha ichida yangi sarlavha va
  `<a>` ichida yangi `<a>` ham yopiladi. Jadvaldan tashqaridagi `<td>/<tr>` e'tiborsiz qoladi.
  Avval yopilmagan kataklar bir-birining ichiga kirib ketardi.
- **Tokenizator**: `<` dan keyin harf bo'lmasa — oddiy matn (`3 < 5`); atribut qiymatidagi `>`
  (`title="a>b"`); `<my-widget>`, `<x:y>` nomlari; `</br>`; `<image>` → `<img>`; BOM; nuqta-vergulsiz
  `&amp &lt &gt &quot &nbsp &copy &reg`.
- **Yangi teglar**: `dialog` (faqat `open` bilan, ramkali), `ruby/rt/rp`, `bdo dir=rtl` (belgilar
  teskari; qator ichidagi `dir` blok yo'nalishini o'zgartirmaydi), `xmp/listing/plaintext` (ichidagi
  teglar aynan matn), `frameset/frame` (har ramka havola), `noframes/noembed/datalist` yashirin,
  `marquee`, `nobr`, `hgroup`, `search`, `output`, `track/param/keygen` (bo'sh teglar).
- Yuklanish self-testi `[ok] HTML bardoshi` — 59 ta holat: 50 tasi matn natijasini, 9 tasi
  daraxt tuzilmasini (elementning otasini) tekshiradi.

### Brauzer: to'liq HTML (`zamin://html` sinov sahifasi)

| Matn teglari va belgilar | Ro'yxatlar (A./iv./teskari), ichma-ich belgilar |
|---|---|
| ![Matn](docs/html-text.png) | ![Ro'yxatlar](docs/html-lists.png) |
| **Jadval: caption, thead, border, colspan** | **Forma: label, radio, range, color, progress, meter** |
| ![Jadval](docs/html-table.png) | ![Forma](docs/html-forms.png) |

- **Matn**: haqiqiy **qalin** (ikki marta chizish), *kursiv* (tasmali qiyalik), `u/ins`, `s/del`,
  `mark`, `small/big`, `sub/sup` (tayanch chiziq bo'yicha), `kbd` ramkasi, `abbr` (nuqtali),
  `q` (qo'shtirnoq), `cite/var/dfn/address`, `font size/color`; CSS `line-through`, `font-style`.
- **Bloklar**: `h1`–`h6`, `dl/dt/dd`, `ol type="1|a|A|i|I"` + `start`/`reversed`/`li value`,
  ichma-ich `ul` belgilari (• ◦ ▪), `figure/figcaption`, `fieldset/legend`,
  **`details/summary`** (bosilsa ochiladi), `<a name>` va **`#yakor`** havolalari.
- **Jadvallar**: `caption`, `thead/tbody/tfoot`, `table border`, `cellpadding`, `colspan`, `rowspan`, `td width`.
  `rowspan` — katak pastki qatorlarga çoziladi (ramkasi birlaşadi), keyingi qatorlarda uning ustuni
  böş joy egallovçi bilan saqlanadi; yuklaniş self-testida tekşiriladi.
- **Media**: `img width/height`, `srcset`, `picture/source`, lazy `data-src`, **`data:` URI**
  (base64 va URL-kodlangan), **ichki `<svg>`** (SVG dekoderimiz bilan), **`<audio>` ijrosi va `<video poster>`** (pastda), `embed/object` va boshqa
  manbali `iframe` kartochkalari (havola orqali yuklab olinadi), **`<iframe>` ichki hujjatlari** (pastda), **`<canvas>` 2D** (pastda).
- **Formalar**: `radio` guruhlari, `label for` va o'rab turgan `label`, `email/number/date/url/tel/search`,
  `color`, `range`, `file`, `progress`, `meter`, `optgroup`.
- **Hujjat**: `<base href>`, `<meta http-equiv=refresh>`, kodlashlar: UTF-8, **windows-1251**,
  latin-1/windows-1252 (`Content-Type` yoki `<meta charset>`), ~250 ta nomli belgi (`&euro;`,
  `&rarr;`, `&alpha;`…, Latin-1 harflari).
- **Shrift**: 170 → **686 belgi** (Latin-1/Extended-A, o'zbek kirill Ўў Ққ Ғғ Ҳҳ, ʻ, yunon,
  tipografiya, strelkalar, matematika, shakllar); glif qidirish — saralangan jadvalda ikkilik qidiruv.

### Brauzer: flex, grid, jadvallar, async/await va tablar

| Flex (yonma-yon kartalar), grid, jadval | async/await, appendChild, classList |
|---|---|
| ![Flex va grid](docs/web-flex-grid.png) | ![Zamonaviy JS](docs/web-modern-js.png) |
| **`<select>` ochiluvchi ro'yxat** | **Tablar (`Alt+T`, `+`, `×`)** |
| ![Select](docs/web-select.png) | ![Tablar](docs/web-tabs.png) |

- **CSS joylashuvi** — `display:flex` (bolalar yonma-yon ustunlar, `gap`, `justify-content`,
  `flex: N`, ustun `width`), `display:grid` (`grid-template-columns: repeat(n, …)`),
  **jadvallar** (`<tr>` — qator, `<td>/<th>` — ustunlar); `>` (bevosita bola) tanlagichi.
  Joylashuv rekursiv: har ustun o'z kengligida qayta joylanadi.
- **position va float** — `position: relative` (`top/left/right/bottom` bilan siljitish,
  oqimdagi joyi saqlanadi), `position: absolute` (eng yaqin joylashgan ajdodga nisbatan;
  `width` bo'lmasa — mazmun kengligida, `right` bilan o'ngga bog'lanadi), `position: fixed`
  (sahifaga nisbatan), `float: left/right` (bloklar va `<img>`: chetga suriladi, keyingi matn
  yonidan toraygan sohada oqadi; ketma-ket floatlar yonma-yon) va `clear: left/right/both`.
  Sinov sahifasi: `zamin://joylasuv`.
- **@media va :hover** — `@media` bloklari endi tashlanmaydi: `min-width`/`max-width`,
  `min-height`/`max-height`, `width`/`height`, diapazon sintaksisi (`(400px <= width < 700px)`),
  `screen`/`all`/`print`, `not`/`only`, `orientation`, `prefers-color-scheme` (yorug'),
  vergul (YOKI) va ichma-ich `@media` (VA); birliklar px/em/rem. So'rovlar brauzer oynasining
  sahifa eniga (CSS pikselda) qarab baholanadi — oyna o'lchami o'zgarib biror qoidaning holati
  almashsa, sahifa qayta tahlil qilinadi (skriptlar qayta bajariladi, aylantirish saqlanadi).
  `:hover` — sichqoncha ostidagi element va uning ajdodlari uchun (`a:hover`,
  `.karta:hover p`): rang, fon, qalinlik, o'lcham, `text-decoration` darhol qayta qo'llanadi.
- **`<canvas>` 2D** — `getContext('2d')` har canvas uchun o'z piksel buferini (ARGB, shaffof fon)
  beradi: `fillRect`, `strokeRect`, `clearRect`, yo'l — `beginPath`/`moveTo`/`lineTo`/`closePath`/
  `rect`/`arc` + `fill` (nonzero, silliqlangan) va `stroke` (`lineWidth`), `fillText`/`strokeText`
  (`font` px, `textAlign`, `textBaseline`), `measureText`; `fillStyle`/`strokeStyle` (nomli, `#hex`,
  `rgb/rgba` alfa bilan), `globalAlpha`; `canvas.width/height` o'zgarsa bufer qayta yaratiladi.
  Sinov: `zamin://html` (Canvas 2D bo'limi), yuklanish self-testida piksellar tekshiriladi.

  ![Canvas 2D](docs/web-canvas.png)
- **text-align va dir=rtl** — `text-align`: `left`/`right`/`center`/`justify` hamda yo'nalishga
  bog'liq `start`/`end` (meros bilan; `-webkit-center` ham). `justify` — so'zlar orasidagi bo'shliq
  kengaytiriladi, oxirgi qator start tomonda qoladi. Qator oxiridagi bo'shliq hisobga olinmaydi —
  o'ngga tekislangan matn chetga aniq taqaladi. `dir="rtl"`/`dir="ltr"` atributi va CSS `direction`:
  blok matni o'ngdan boshlanadi, ro'yxat va iqtibos chekinishi o'ng tomonga o'tadi (belgi `•`/`1.`
  va iqtibos chizig'i o'ngda), `<pre>` qatorlari ham tekislanadi, flex/grid/jadval ustunlari
  o'ngdan chapga joylashadi. JS: `el.style.textAlign`/`direction`. Sinov: `zamin://matn`.

  ![text-align va dir=rtl](docs/web-rtl.png)
- **Yumaloq burchaklar (`border-radius`) — silliq va tishchasiz** — burchak qamrovi endi har
  piksel ichida teng taqsimlangan 4×4 namuna bilan hisoblanadi (avval namunalar piksel markazidan
  siljigan edi va yoy bo'ylab qirrali "tishchalar" chiqardi); yoy kesib o'tgan har piksel kamida
  kichik qamrov oladi (teshik qolmaydi). Yuqoridan qisman aylantirilgan quti endi faqat yuqori
  burchaklarini to'g'ri burchakka aylantiradi — pastki burchaklari yumaloq qoladi, yuqori chegara
  chizig'i esa ko'rinmaydi. Yuklanishdagi `self_test_round` qamrovni (r=1..30: ichkarida 255,
  tashqarida 0, monoton) va ofscreen buferda hech bir piksel fon/quti rangidan to'qroq emasligini
  tekshiradi.

  Veb quti endi **bitta o'tishda** chiziladi (`gfx::round_box`): fon (rang yoki
  `linear-gradient`) va `border` har piksel uchun tashqi va ichki (radius − qalinlik, markazi
  bir xil — CSS kabi) qamrov bo'yicha aralashtiriladi. Shu sababli chegara ostidan fonning AA
  cheti chiqmaydi, chegara halqalari orasida "chok" qolmaydi, gradientli quti ham chegarali
  bo'la oladi. Aylantirilgan quti endi to'liq geometriya bilan (yuqoridan ko'rinmaydigan qatorlar
  `skip` bilan) chiziladi: qisman ko'rinadigan yoy va radius aylantirishda o'zgarmaydi.
  `self_test_round` kengaytirildi: r=1..30 va chegara 1..4 px da `round_ring`, bir rangli va
  gradientli qutilar yorug' va to'q fonda — hech bir piksel fon/quti/chegara ranglarining eng
  to'qidan to'qroq emas; chegara rangi fon bilan bir xil bo'lsa natija oddiy quti bilan aynan
  bir xil; aylantirilgan quti to'liq qutining pastki qismi bilan aynan bir xil. `zamin://matn`
  ga `border: 2px solid`, `box-shadow`, gradient, gradient+chegara, ota fon ustidagi bola blok,
  flex va rtl ichidagi bloklar qo'shildi. Skrinshot tekshiruvchisi:
  `scripts/agent/check_corners.py surat.png` — har blok burchagi atrofidagi 6×6 hududda fondan
  va blok rangidan to'qroq piksel qidiradi. (Ichma-ich quti modeli endi bor — pastga qarang.)

  **Regressiya tekshiruvi:** `scripts/agent/verify.sh full` endi yuklanish sinovidan keyin
  `shot.py` bilan brauzerni ochib, beshta surat oladi — `zamin://matn` (boshi va yarim
  aylantirilgan holati), `zamin://bezak`, `zamin://inline`, `zamin://overflow` — va har birini
  `check_corners.py` dan o'tkazadi. Tekshiruvchi bloklarni
  sahifa bo'yicha avtomatik taniydi: fon — sahifa chap chetidagi rang, qutilar — sahifada ko'p
  uchraydigan aniq ranglar (opacity bilan aralashganlari ham) va to'yingan piksellar
  (gradientli qutilar); `-v` bilan bloklar va burchaklar ro'yxatini chiqaradi. Tekshiruvchining
  o'zi ham sinanadi: burchak yaqiniga bitta qora piksel chizilgan surat 1 qaytarishi shart.
  Tuzatildi: `opacity < 1` li yumaloq quti aylantirilganda pastki burchaklari to'g'ri burchakka
  aylanib qolardi — endi `gfx::round_box_a` (alfa bilan, to'liq geometriya + `skip`) ishlatiladi.
  `self_test_round` ga alfa 128 bilan chizilgan qutilar qo'shildi (bir rangli va chegarali,
  yorug'/to'q fon, aylantirilgan holat).

  **Har xil ekran o'lchamlari va VPS yo'li:** Netcup VNC odatda boshqa o'lcham beradi (virtio-gpu
  `GET_DISPLAY_INFO`), shuning uchun `verify.sh full` endi `zamin://matn` ni 1024×768, 1280×800 va
  1920×1080 da, hamda UEFI + ACPI + GICv3 + `virtio-gpu-pci` yo'lida (1920×1080) suratga oladi —
  jami 10 ta surat (`[ok] burchaklar: 10 surat toza`); har surat o'lchami so'ralgan o'lchamga mos
  kelishi ham tekshiriladi. `shot.py` ga `--size WxH` (virtio-gpu `xres`/`yres`) va `--vps`
  (BOOTAA64.EFI + PCI qurilmalar) qo'shildi; bosish nuqtalari (`@browser`, `@max`, `@addr`,
  `@center`, `@park`) va `check_corners.py` ning sahifa sohasi endi `scripts/agent/zgeom.py` dan —
  `gui.rs` geometriya formulalarining nusxasi — surat o'lchamiga qarab hisoblanadi; sahifalar
  havola bosish o'rniga manzil satriga URL yozib ochiladi (`u,zamin://matn`). O'z-o'zini sinash
  (qora piksel → 1) 1280 va 1920 suratlarda bajariladi.
  Tuzatildi: (1) element ostidagi keskin `box-shadow` (blur 0) burchak yoyidagi AA pikselda quti
  bilan ikki marta qo'shilib, fon va qutidan to'qroq "tishcha" berardi — endi soya pikselning
  faqat element *tashqarisidagi* qismiga chiziladi (CSS dagi kabi); (2) CSS uzunliklari
  (radius, chegara, padding, soya ofseti) ekran masshtabida kesib tashlanardi (`as usize`) —
  endi `gfx::px_round` bilan eng yaqin butun pikselga yaxlitlanadi. `self_test_round` ga kasr
  boshlanish nuqtasi (x = 10.5, y = 4.5) va toq radius (r = 7) holatlari qo'shildi: soya + quti
  + chegara, burchak tashqarisi fon/soyadan to'q emas, keskin soya quti chetida ko'rinmaydi.

  ![Yumaloq burchaklar: zamin://matn](docs/web-text-align.png)
  ![zamin://matn, 1920×1080](docs/web-corners-1920.png)

  **GOP zaxira ekrani yölida ham** (virtio-gpu yöq, QEMU `-device ramfb`, UEFI + ACPI):
  `check_corners.py --gop KERNEL PAPKA` zamin://matn (boşi va yarim aylantirilgan),
  zamin://bezak, zamin://inline va zamin://overflow ni ikki ekranda suratga olib tekşiradi — **1280×800**,
  qator qadami 1344 piksel (`stride != width`), **RGBX** bayt tartibi, `-cpu max`; va
  **1024×768** (EDK2 ning öz ramfb rejimi), **BGRX**, `-cpu neoverse-n1`. EDK2 ramfb faqat
  640×480 / 800×600 / 1024×768 beradi, şuning uçun QEMU ga `-fw_cfg
  name=opt/zamin/ramfb,string=1280x800@1344:rgbx` berilsa yadro (`src/drivers/fwcfg.rs`)
  ramfb ni fw_cfg DMA orqali (`etc/ramfb`, DRM `XB24`/`XR24`) öziga ajratilgan yangi buferga
  qayta sozlaydi va GOP örniga uni işlatadi (jurnal: `ramfb: qayta sozlandi 1280x800, format
  RGBX, qator 1344 piksel`). fw_cfg faqat DTB dagi `qemu,fw-cfg-mmio` yoki ACPI OEM ID
  `BOCHS ` (QEMU) bölsa, "QEMU" imzosi va DMA imkoniyati tekşirilgandan keyin işlatiladi;
  fayl bölmasa (haqiqiy VPS) hech narsa özgarmaydi. Natija: 232 burçak, to'q piksel 0 —
  `fb.rs` dagi köçiriş (qator qadami, R/B almaştiriş) burçak AA piksellarini buzmaydi.
  `verify.sh full` ga ulangan (UEFI firmware bölmasa — SKIP); spetsifikatsiya tahlili
  self-testda (`[ok] ramfb spetsifikatsiyasi`).

  ![GOP (ramfb) 1280×800, RGBX, qadam 1344: zamin://bezak](docs/web-corners-gop.png)

  **Qorong'i fonda va qorong'i mavzuda ham**: ichki sinov sahifalari `?fon=RGB` / `?fon=RRGGBB`
  parametrini qabul qiladi (`zamin://matn?fon=111` → `body{background:#111}` va o'qiladigan
  matn rangi), şunda bloklar `luma < 128` yölida çiziladi. `verify.sh full` avval Zamin paneli
  orqali mavzu rangini almaştiradi, keyin zamin://matn (boşi va pastki bezak bölimi) va
  zamin://bezak ni #111 fonda, taqqoslaş uçun esa och fonda (`?fon=fff`, zamin://bezak)
  suratga oladi. `check_corners.py --strict` qat'iy tekşiruvi: har burçakdagi 3×3 piksel sahifa
  foni va blok rangi (çegara bölsa — çegara) orasida, ikkalasidan ham to'qroq piksel yöq;
  yumaloq burçakning eng çetki pikseli taşqi fondan (soya bölsa — soya bilan) 8 birlikdan köp
  farq qilmaydi. Çegarali qutining içki foni alohida blok bölib topilganda burçak avval haqiqiy
  taşqi qirragaça aniqlaştiriladi. Tekşiruvçining özi ham sinanadi: çetki pikseli yarim
  aralaştirilgan surat 1 qaytarişi şart (`[ok] burchaklar (qorong'i)`). Natija: qorong'i va och
  fonda tişça yöq.

  ![Qorong'i fon (#111): zamin://matn bezak bölimi](docs/corners-dark.png)
  ![Och fon (#fff): zamin://matn bezak bölimi](docs/corners-light.png)

  ![Aylantirilgan holat: pastdan kesilgan flex/rtl bloklar](docs/web-round-scroll.png)

  **Har burçak uçun alohida radius, foiz va katta radiuslar**: `border-radius` endi 1–4 qiymatli
  yozuvni (`10px 0 20px 5px` — çap-yuqori, öng-yuqori, öng-pastki, çap-pastki; `/` dan keyingi
  qism e'tiborsiz) va `border-top-left-radius` … `border-bottom-left-radius` xossalarini qabul
  qiladi; 60 px çeklovi olib taşlandi. Foiz CSS kabi hisoblanadi — gorizontal radius qutining
  enidan, vertikali böyidan (kvadratda `50%` — doira, nokvadratda — ellips). Bir tomondagi
  ikki radius yiğindisi tomondan oşsa, hamma radius bir xil `f = min(tomon / yiğindi)`
  koeffitsiyentga kiçraytiriladi (`border-radius: 999px` → "tabletka"). Fon, çegara, gradient,
  opacity va `box-shadow` bitta primitivda (`gfx::round_box`, `gfx::fit_radii`, elliptik
  `corner_cov_e`) çiziladi: AA qirrasi içki töldiriş bilan bir xil qamrovdan olinadi, soya
  har burçak masofa funksiyasi (`rrect4_sdf`) bilan hisoblanadi. Aniq `padding: 0` endi
  fonli qutiga eng kiçik içki çekiniş qöşmaydi (doira avatar haqiqatan kvadrat qutida).
  Self-test: `[ok] CSS radius` (1/2/3/4 qiymat, alohida burçaklar, %, kiçraytiriş) va
  `[ok] yumaloq burçaklar` (0 radius bilan aralaş, > 60 px, doira/ellips, qalin çegara, soya).
  zamin://matn va zamin://bezak oxiriga yangi bloklar qöşildi (turli burçaklar, 50% doira
  avatar, 0 radiusli burçak bilan aralaş, qalin çegara + 80 px radius, qorong'i fon).
  `check_corners.py` endi har burçak yoyini butunlay tekşiradi (`arc_corner`): radius bbox
  qirralaridan baholanadi, zona içidagi har qator/ustun çetdan içkariga yuriladi va AA
  çetidagi piksellar içki fon, mahalliy töldiriş va taşqi fondan to'q bölsa — nuqson.
  Tekşiruvçining özi ham sinanadi: doira avatar yoyiga qöyilgan bitta qora piksel topilişi şart.
  Tezlik: `box-shadow` endi element qamrovini quti bilan bir xil butun sonli `rr_cov` dan oladi,
  töğri qirralar böylab yumşatiş jadvaldan (sqrt faqat burçak yoylarida), gradient esa 16.16
  fiksirlangan nuqtada — softfloat nişonida soyali/gradientli sahifa kadri ~1.6 s dan ~0.3 s ga
  tuşdi (manzil satriga yozişda tugmalar yöqolmaydi).

  ![Har burçak alohida radius: zamin://bezak](docs/web-radius.png)
  ![Katta radius, qalin çegara, tabletka: zamin://matn oxiri](docs/web-radius-matn.png)
- **Ichma-ich blok konteynerlari** — ota blokning foni, chegarasi, padding'i va soyasi endi bola
  bloklarni haqiqatan o'rab oladi (karta ichida karta, sidebar ichidagi bloklar). `html::Block`
  eng yaqin quti (`bgk`) dan tashqari ajdod qutilar zanjirini saqlaydi (`outer: Vec<Cbox>` —
  seriya, fon, gradient, chegara, radius, padding, kenglik, chekinishlar, soya, opacity,
  `position: relative` siljishi); `Block::chain()` to'liq zanjirni beradi. `lay()` ochiq
  qutilar stekini yuritadi: har yangi quti ota qutining kontent sohasida (chap/o'ng chekinishlar
  yig'iladi) ochiladi, ota bezagi bolalarnikidan oldin chiziladi va barcha bolalar balandligini
  qamraydi; keyingi blok zanjirida yo'q qutilar ichkaridan tashqariga yopiladi (pastki
  padding + chegara + margin). Qo'shni bloklar `bgk` bo'yicha bitta qutiga birlashishi saqlandi.
  `zamin://matn` dagi `position: relative` aylanma yo'li olib tashlandi — endi oddiy
  `<div class=ota><div class=bola>…</div></div>` va 3 darajali misol. Sinov:
  `self_test_nested` (ota `padding:16px; border:2px` ichidagi bola x = ota x + 18, ota balandligi
  oxirgi bola pasti + padding dan kam emas, 3 darajada har bezak o'z otasi ichida).

  ![Ichma-ich konteynerlar: zamin://matn](docs/web-nested.png)
- **CSS `linear-gradient` va `box-shadow`** — `background` / `background-image` da
  `linear-gradient(<yo'nalish>, rang1 [joy%], rang2, …)`: yo'nalish — `to bottom|top|left|right`
  (va burchaklar, masalan `to top right`), `<N>deg`, `turn`, `rad` (standart — pastga); 2–6 rang
  to'xtashi (`#hex`, nomli, `rgb()`), joyi berilmaganlar teng taqsimlanadi. Ixtiyoriy burchakli
  gradient piksel bo'yicha hisoblanadi va `border-radius` silliq burchaklari bilan chiziladi
  (aylantirilganda rang chizig'i butun quti bo'yicha qoladi). `box-shadow: dx dy [blur [spread]]
  rang` (`rgba` alfa bilan) — yumaloq to'g'riburchak masofa funksiyasi orqali yumshoq soya,
  quti ostiga emas, atrofiga chiziladi; `none` — o'chiradi, `inset` hozircha e'tiborsiz. Yaroqsiz
  qiymatlar (yopilmagan `linear-gradient(`, noma'lum yo'nalish, rangsiz soya) panic qilmasdan
  tashlab yuboriladi va oldingi fon saqlanadi. JS: `el.style.background`/`boxShadow`. Sinov:
  `zamin://bezak`, yuklanish self-testida `self_test_decor` (35 tekshiruv).

  ![Gradient va soya: zamin://bezak](docs/web-gradient.png)
- **CSS `height` / `min-height`, `line-height` va `text-transform`** — `height` va `min-height`
  (px, em, rem, pt; `%` va `vh` — ko'rish maydoni balandligidan) blok darajasidagi elementlarga
  qo'llanadi va bolalarga meros bo'lib o'tmaydi: quti (fon, chegara) kamida shu balandlikda
  chiziladi, kontentsiz `div` ham joy egallaydi (keyingi blok pastga suriladi). `height` kontentdan
  kichik bo'lsa kontent tashib chiqadi, lekin keyingi blok belgilangan balandlikdan keyin
  boshlanadi. `line-height` — raqam (ko'paytuvchi, bolalarga shunday o'tadi), `px`/`em`/`%`
  (hisoblangan qiymat) yoki `normal`; matn qator ichida markazlanadi. `text-transform:
  uppercase|lowercase|capitalize|none` — meros bo'lib o'tadi, Unicode bo'yicha: yangi lotin
  alifbosi (ö/Ö, ğ/Ğ, ş/Ş, ç/Ç) va kirill (ш/Ш, ў/Ў, қ/Қ, ғ/Ғ, ҳ/Ҳ); `capitalize` so'z ichidagi
  tutuq va apostrofni (oʻ, gʻ, ʼ, ') yangi so'z deb hisoblamaydi, teglar chegarasida ham to'g'ri
  ishlaydi. Sinov: `zamin://matn` (yangi bo'lim), yuklanish self-testida `self_test_box_height`
  (23 tekshiruv: tahlil, meros, harf o'zgarishi va haqiqiy joylashuv o'lchovlari).

  ![height, line-height va text-transform: zamin://matn](docs/web-box-height.png)
- **CSS `overflow`, `white-space`, `text-overflow: ellipsis` va `opacity`** — `overflow: hidden`
  (`auto` / `scroll` / `clip` hozircha shunday ishlaydi, `overflow-x/-y` ham) blok bolalarini
  konteyner to'rtburchagi bilan kesadi: fon/chegarasi bo'lsa — chegara ichidagi soha, aks holda
  `height` bilan cheklangan soha; butunlay tashqaridagi elementlar tashlanadi, qisman
  ko'rinadiganlari chizishda `set_clip` bilan qirqiladi. `white-space: nowrap` — qator o'ralmaydi;
  `pre` / `pre-wrap` — bo'shliqlar va `\n` saqlanadi (`pre-wrap` o'raladi); `pre-line` — bo'shliqlar
  yig'iladi, `\n` saqlanadi (meros bo'lib o'tadi). `text-overflow: ellipsis` sig'magan qatorni `…`
  bilan tugatadi, qator eni konteynerdan oshmaydi. `opacity` (0..1 yoki %) — ajdodlar bo'yicha
  ko'paytiriladi: quti foni yarim shaffof (`fill_round_rect_a`), gradient/chegara va matn ranglari
  orqa fon bilan aralashtiriladi. Sinov: `zamin://overflow`, yuklanish self-testida
  `self_test_overflow` (25 tekshiruv: tahlil, meros, qirqish, nowrap, ellipsis, pre va opacity).

  ![overflow, ellipsis, pre va opacity: zamin://overflow](docs/web-overflow.png)
- **CSS maxsus xossalar `var(--x)` va `calc()`** — `--nom: qiymat` e'lonlari elementda saqlanadi
  va bolalarga meros bo'ladi (bola ularni qayta belgilay oladi; `:root` endi faqat hujjat ildiziga
  mos keladi). Qiymat qo'llanishidan oldin `var(--nom[, zaxira])` almashtiriladi: ichma-ich `var`
  va zaxira qiymatlar (zaxira ichida yana `var`) ishlaydi; o'zgaruvchi ichidagi `var()` e'lon
  qilingan elementda yechiladi. Sikl (`--a: var(--b); --b: var(--a)`) panic bermaydi — 8 darajada
  to'xtaydi va o'zgaruvchi yaroqsiz deb hisoblanadi. `calc()`: `+ - * /`, qavslar, ichma-ich
  `calc()`, birliklar `px`/`em`/`rem`/`pt`/`vw`/`vh`/`%`; turli birliklar aralashsa (`100% - 2em`)
  kontekstda hisoblanadi. `width`/`max-width` dagi foizli `calc` maket bosqichida yechiladi:
  `(foiz, true)` + px bo'lagi (`wpx`) sifatida saqlanadi va konteyner eniga nisbatan hisoblanadi
  (flex ustunlari, ichma-ich qutilar, float/absolute). `margin`/`padding` dagi `%` (oddiy yoki
  `calc` ichida) taxminiy konteyner eniga nisbatan. Noto'g'ri ifoda (`calc(50% - )`, `10px * 2px`,
  nolga bo'lish, topilmagan zaxirasiz `var`) xossani e'tiborsiz qoldiradi. Sinov:
  `zamin://ozgaruvchi` (`:root` o'zgaruvchilari bilan tugmalar va kartalar, `width: calc(50% -
  20px)` li ikki ustun), yuklanish self-testida `css::self_test_vars` (17 tekshiruv: `var(--c)`
  rangi, zaxira, meros va qayta belgilash, sikl, `calc(10px + 2em)` = 42 (16px shrift),
  `calc(50% - 20px)` = 280 (600 enli konteyner)).

  ![var() va calc(): zamin://ozgaruvchi](docs/web-vars.png)
- **CSS tanlagichlar: `>`, `+`, `~`, `[atribut]`, `:nth-child(an+b)`, `:not()`** — tanlagich endi
  to'liq tokenlarga ajratiladi (qavslar, `[ ]` va tirnoqlar ichidagi vergul/bo'shliq hisobga olinadi)
  va zanjir **o'ngdan chapga** qaytish (backtracking) bilan moslanadi: avlod (bo'shliq), bola (`>`),
  darhol keyingi qo'shni (`+`) va keyingi qo'shnilar (`~`). Atributlar: `[a]`, `[a=v]`, `[a~=v]`,
  `[a^=v]`, `[a$=v]`, `[a*=v]`, `[a|=v]`, registrsiz `i` bayrog'i (`[type=text i]`). Psevdo-klasslar:
  `:first-child`, `:last-child`, `:only-child`, `:nth-child(an+b)` (`odd`, `even`, `-n+3`,
  `3n - 1`), `:nth-last-child()`, `:first-of-type`, `:nth-of-type()`, `:not(ro'yxat)`. HTML
  tahlilchisi har bir ochiq element uchun bolalar ro'yxatini (oldingi qo'shnilar) va tartib
  raqamini yuritadi; `:last-child` uchun manba oldindan ko'rib chiqiladi (yopilmagan `<li>`/`<p>`
  ham hisobga olinadi). Bu ma'lumotlar faqat qoidalarda kerak bo'lsa yig'iladi (`css::needs`), qayta
  uslublashda (`:hover`, `classList`) esa `ElInfo` dagi `nth`/`after` dan olinadi. **Kaskad**
  endi specificity bo'yicha: avval brauzer uslublari, keyin muallif qoidalari `(id, klass/atribut/
  psevdo, teg)` tartibida, teng bo'lsa manba tartibida; `:not(X)` — X ning specificity'si.
  Noto'g'ri yoki qo'llanmaydigan tanlagich (`a[`, `:nth-child(2n+)`, `::before`, `:focus`) panic
  bermaydi — vergulli ro'yxatda faqat o'sha tanlagich tashlanadi. `input[type=password]` kabi
  qoidalardagi fon, ramka va matn rangi forma maydonlariga ham qo'llanadi. Sinov:
  `zamin://tanlagich` (zebra jadval `tr:nth-child(odd)`, `li + li` ajratgich chiziq,
  `input[type=password]`, `.karta:not(.faol)`), yuklanish self-testida
  `css::self_test_selectors` (27 tekshiruv: `ul > li` nevaraga mos kelmaydi, `h1 + p` / `h1 ~ p`,
  `nth-child(2n+1)` → 1,3,5, `nth-child(-n+3)` → 1..3, `[href^="https"]`, `[type=text i]`,
  `:not(.a)` specificity'si = `.a`, noto'g'ri tanlagichlar, HTML orqali zebra va `:last-child`).

  ![CSS tanlagichlar: zamin://tanlagich](docs/web-selectors.png)
- **CSS `display: inline-block` va `visibility: hidden`** — inline-block element endi oddiy
  qator elementi emas, balki **qatorda turadigan o'lchamli quti**: `width` (px / % / `calc()`) yoki
  mazmunga teng kenglik (shrink-to-fit), `padding`, fon, chegara, `border-radius`, soya va `height`
  saqlanadi. Ketma-ket inline-block qo'shnilar bir qatorda yonma-yon (oraliq — bitta bo'shliq
  kengligi) joylashadi, sig'magani keyingi qatorga o'tadi; ota `text-align: center/right` qatorni
  markazlaydi / o'ngga suradi; `vertical-align`: `baseline` (birinchi matn qatorlari bir chiziqda),
  `middle`, `top`, `bottom`. Navigatsiya menyulari, tugmalar va nishonlar (`.badge`) shunday
  chiziladi. `visibility: hidden` / `collapse` endi `display: none` emas: element **joyi saqlanadi**
  (matn kengligi, quti padding'i va chegarasi), o'zi chizilmaydi va bosilmaydi; meros bo'lib o'tadi,
  bolada `visibility: visible` bilan qaytadi (JS `classList` orqali ham). Sinov: `zamin://inline`
  (uchta tugma, nishonlar, `vertical-align`, `visibility` va `display: none` taqqoslash);
  yuklanish self-testlarida `css::self_test_inline` (inline-block / vertical-align / visibility
  tahlili, meros) va `gui::self_test_inline` (maket: 3 quti bir xil `y` da, `x` o'sib boradi, fon va
  radius, 400 px oynada keyingi qatorga o'raladi, yashirin element kengligi saqlanadi).
  `verify.sh` bu sahifani ham suratga olib `check_corners.py` dan o'tkazadi (GOP yo'lida ham).

  ![inline-block va visibility: zamin://inline](docs/web-inline.png)
- **CSS `z-index`, `box-sizing` va `list-style-type`** — joylaşgan elementlar (`position:
  relative / absolute / fixed`) endi `z-index` (butun son yoki `auto`) böyiça **qatlamlarda**
  çiziladi: sahifa qatlamlari ösiş tartibida, har birida avval bezaklar (fon, çegara, soya), keyin
  matn; teng `z` — hujjat tartibi (barqaror). Manfiy `z-index` oddiy oqimdan (0) oldin, yaʼni matn
  ostida çiziladi. Element qatlamni eng yaqin `z-index` li joylaşgan ajdodidan oladi (içma-iç
  bölsa — içkisi). `box-sizing`: standart **`content-box`** — `width` kontent eni, quti eni
  `width + 2·(padding + çegara)`; **`border-box`** (`*{box-sizing:border-box}` reset uslublari) —
  taşqi en aynan `width`. Foizli enda padding px bölagi sifatida qöşiladi, quti ota kengligidan
  oşmaydi. `list-style-type` / `list-style` (meros): `disc`, `circle`, `square`, `decimal`,
  `lower-alpha` / `upper-alpha` (`-latin`), `lower-roman` / `upper-roman`, `none`; `<ol start>`,
  `type`, `reversed`, `<li value>` bilan birga işlaydi, `ul` ga ham raqamli tur berilişi mumkin.
  Tuzatiş: absolute / float element taşqaridagi ajdodning `height` ini endi özlaştirmaydi.
  Sinov: `zamin://qatlam`; yuklanişda `css::self_test_layers` (22: uçala xossa, `auto`, kasr va
  harfli yaroqsiz qiymatlar, `padding-box`, meros) va `gui::self_test_layers` (border-box taşqi
  en = width, content-box = width + padding, z-index çiziş tartibi −1 → 0 → 1 → 2, matn qatlami,
  `I.`/`II.`, `none`, `c.` (`start=3 type=a`), `▪`). `verify.sh full` sahifani suratga olib
  `check_corners.py` dan ötkazadi.

  ![z-index, box-sizing, list-style-type: zamin://qatlam](docs/web-qatlam.png)
- **CSS `::before` / `::after` psevdo-elementlari va `letter-spacing`** — tanlagiç tahlilçisi
  `::before` / `::after` (eski `:before` / `:after` yozuvi, katta-kiçik harfsiz) ni qabul qiladi;
  psevdo-element faqat zanjirning oxirgi bölagida bölişi mumkin, undan keyin faqat `:hover`
  (`a::before:hover`). `::marker`, `::placeholder`, `::selection` kabilar avvalgidek taşlanadi.
  Psevdo qoidalar elementning özi uçun qöllanmaydi; alohida kaskad (`css::compute_pseudo`)
  elementning hisoblangan uslubidan meros oladi va `content` ni öqiydi: `"…"` / `'…'` (`\"`,
  `\\`, `\A` — yangi qator, `\201C` kabi hex escape), `attr(nom)`, `open-quote` / `close-quote`
  (“ ”), `counter()` — böş, `none` / `normal` — psevdo-element yöq. Natija — elementning birinçi
  (`::before`) yoki oxirgi (`::after`) bolasi sifatida sintetik qator içi tugun (rang, shrift,
  qalinlik, `text-transform` va h.k. bilan); `display: block` / `inline-block` bölsa — alohida
  blok (fon, padding, radius bilan); `content: ''` + `display: block` + `height` — böş bezak
  bloki (ajratgiç çiziq). Psevdo-elementlar DOM (JS) ga qöşilmaydi; uslublarda ular bölmasa
  hisoblanmaydi (tezlik). `letter-spacing` (px / em, manfiy ham; meros) matn ölçaşda va
  çizişda (belgima-belgi) qöllanadi. Sinov: `zamin://psevdo`; yuklanişda `css::self_test_pseudo`
  (33: tanlagiçlar, `content` qiymatlari, kaskad ajratilişi, `has_pseudo`, `letter-spacing`) va
  `html::self_test_pseudo` (tartib `[ichida qalin]` — before → bolalar → after, havola ` ↗`,
  “iqtibos”, `attr(data-n)`, blok va bezak bloki, span `letter-spacing`).

  ![::before, ::after, letter-spacing: zamin://psevdo](docs/web-psevdo.png)
- **`<iframe>` — ichki hujjat haqiqiy chiziladi** — `srcdoc="…"` (belgilar bilan kodlangan yoki
  tirnoq ichida xom HTML) alohida hujjat sifatida **o'z CSS i bilan** tahlil qilinadi va ramka-quti
  ichida chiziladi: fon — ichki `body` foni (bo'lmasa oq), `width` (px yoki %) yoki CSS `width`,
  `frameborder="0"`. Ichki `<style>` ota sahifaga oqib chiqmaydi; ichki elementlar ota JS dan
  ajratilgan (id/klass/onclick ko'rinmaydi), ichki rasmlar va SVG yuklanadi. **Bir xil manbali
  `src`** (o'sha sxema+xost, ichki `zamin://` sahifalar yoki mahalliy fayllar) fonda yuklanadi va
  `srcdoc` ga aylantiriladi (4 tagacha, 2 daraja ichma-ich; `@media` qayta tahlilida saqlanadi).
  Boshqa manbali `src` — avvalgidek havola-kartochka. Cheklovlar: ichki skriptlar bajarilmaydi,
  `height` hisobga olinmaydi (ramka mazmun bo'yicha cho'ziladi), ichki havolalar asosiy sahifani
  ochadi. Sinov: `zamin://ramka`, yuklanish self-testida 8 tekshiruv.

  ![iframe ichki hujjatlari](docs/web-iframe.png)
- **`<audio>` / `<video>`** — `<audio>` endi ijro tugmasini beradi: `▶ Ijro / ■ to'xtatish` bosilsa
  fayl (`src` yoki `<source>`; bir nechta manba bo'lsa **WAV** afzal ko'riladi) yuklanadi, o'z
  dekoderlarimiz bilan (WAV · AIFF · FLAC · MP3 · OGG) PCM ga aylantiriladi va **virtio-sound**
  orqali fonda chalinadi; qayta bosilsa — to'xtaydi. Bildirishnomada nom, chastota va davomiylik.
  Qurilma bo'lmasa (`-device virtio-sound-device` yo'q) — ogohlantirish. `data:` URI ham ishlaydi;
  `↓ yuklab olish` havolasi saqlanadi. `<video poster="…">` — **poster rasmi** (`width/height`
  bilan, rasm kabi yuklanadi; `data:` SVG ham) chiziladi, bosilsa video fayl ochiladi/yuklanadi.
  Zaxira matn yashirin. Sinov: `zamin://html` (Media bo'limi, namuna `zamin://namuna.wav`),
  yuklanish self-testida 6 tekshiruv.

  ![audio ijrosi va video poster](docs/web-media.png)
- **JS** — `async function`, `async () =>`, `await` (fetch va taymerlarni kutadi),
  `localStorage`/`sessionStorage`, `document.cookie`.
- **DOM** — har bir element ro'yxatda (ota-bolasi bilan): `innerHTML = "<b>…</b>"` (HTML
  tahlil qilinadi), `createElement` + `appendChild`/`append`, `insertAdjacentHTML`,
  `querySelector(All)` (`#id`, `.klass`, `teg`, `teg.klass`), `getElementsByClassName/TagName`,
  `classList.add/remove/toggle/contains` (uslub qayta qo'llanadi), `className`, `hidden`,
  `parentElement`, `children`, `remove()`, `setAttribute`; bosish hodisasi **qalqib chiqadi**
  (ota elementlar ishlovchilari ham ishlaydi). `display:none` elementlar ham quriladi —
  JS keyin ko'rsata oladi.
- **HTTP cookie** — `Set-Cookie` saqlanadi, keyingi so'rovlarda `Cookie:` yuboriladi.
- **Doimiy xotira** — `localStorage` va cookie lar foydalanuvchining `~/.zamin/localstorage`
  hamda `~/.zamin/cookies` fayllariga (shifrlangan ZaminFS orqali) yoziladi: qayta
  yuklangandan keyin ham saqlanib qoladi. Har foydalanuvchining o'z ombori bor; tizimga
  kirilmagan bo'lsa — faqat xotirada. Format — TAB bilan ajratilgan satrlar (`\t`, `\n`, `\\`
  qochiriladi). O'zgarish bo'lmasa diskka qayta yozilmaydi.
- **`<select>/<option>`** — ochiluvchi ro'yxat, forma bilan yuboriladi, JS `.value`.
- **Tablar** — `Alt+T` yoki `+` — yangi tab, `×` yoki `Alt+W` — yopish; har tab o'z sahifasi,
  tarixi va JS holati bilan; nofaol tablar ham fonda yuklanadi.

### Brauzer: formalar, fetch() va quti modeli

| Forma (quti modeli: border, radius, max-width, margin:auto) | Natija: `location.search` + `URLSearchParams` |
|---|---|
| ![Formalar](docs/web-forms.png) | ![Natija](docs/web-result.png) |
| **HTTP: `fetch` GET/POST (JSON) va POST forma** | **Tarix: `zamin://tarix`** |
| ![fetch va POST](docs/web-fetch-post.png) | ![Tarix](docs/web-history.png) |

- **Formalar** — `<form action method=get|post>`, `<input>` (text, password, checkbox,
  submit, hidden), `<textarea>`, `<button>`. Maydonni bosib yozish, `Tab` — keyingisi,
  `Enter` — yuborish, `Esc` — fokusdan chiqish. GET — so'rov satri, POST — tana
  (`application/x-www-form-urlencoded`); JS: `input.value/checked`, `submit` hodisasi
  va `preventDefault()`.
- **`fetch()` + Promise** — `.then/.catch/.finally`, `new Promise`, `Promise.resolve/reject/all`,
  javob: `status`, `ok`, `text()`, `json()`; `fetch(url, {method: "POST", body})`.
  So'rovlar fon vazifasida bajariladi, natija mikrovazifalar navbati orqali.
  Qo'shimcha: `JSON.parse`, `encodeURIComponent/decodeURIComponent`, `URLSearchParams`,
  `location.href/search/host/pathname`.
- **HTTP** — `net::http::send` (istalgan usul + tana), 303 dan keyin GET.
- **CSS quti modeli** — `margin` (shu jumladan `auto` — markazlash), `padding`, `border`,
  `border-radius`, `width`/`max-width` (px, %); qo'shni bloklar bitta quti bo'lib chiziladi.
- **Tarix** — `zamin://tarix` (oxirgi 50 sahifa, vaqti bilan).

### Brauzer: CSS, JavaScript, rasmlar va fonda yuklash

| Bosh sahifa: CSS + JS (jonli soat, tugma) | JS va CSS sinovi + F12 konsoli |
|---|---|
| ![Bosh sahifa](docs/browser-home.png) | ![JS sinovi](docs/browser-js.png) |
| **Tashqi CSS, JS va PNG rasm (HTTP)** | **Fayl yuklab olish → ~/Yuklamalar** |
| ![CSS va rasm](docs/browser-css-img.png) | ![Yuklab olish](docs/browser-download.png) |

- **JavaScript (`js` moduli, noldan)** — leksik tahlil → AST → bajarish. `let/const/var`,
  funksiyalar (deklaratsiya, ifoda, strelkali), yopilmalar, `if/for/while/do`, `for…of/in`,
  `try/catch/throw`, `switch/case/default` (fall-through bilan), `?:`, `&&`/`||`/`??`,
  `??=`/`||=`/`&&=`, `...` (spread massivda, chaqiruvda va obyektda `{...o}`), hisoblangan
  kalitlar `{[k]: v}`, **destrukturlash** (`let [a, b = 2, ...r] = …`, `const {x, y: z, ...o} = …`,
  almashtirish `[a, b] = [b, a]`, `for (const [k, v] of …)`), standart va `...rest`
  parametrlar (`function f(a, b = a * 2, ...c)`, `({n, m = 1}) => …`), **`class`**
  (`constructor`, metodlar, `static` metod va maydonlar, nusxa maydonlari `x = 1`, `#xususiy`,
  `extends`, `super(…)`, `super.metod()`, `get`/`set` — obyekt literalida ham), `instanceof`
  (prototip zanjiri), strelkali funksiyada leksik `this`, **RegExp** (`/…/gimsy` literal va
  `new RegExp`, `test/exec`, `lastIndex`; satrda `match/matchAll/search/replace/replaceAll/split`
  naqsh yoki almashtiruvchi funksiya bilan, `$1 $& $<nom>`), **`Map`/`Set`** (`get/set/add/has/delete/
  forEach/size`, `for…of`, `[...s]`, `Array.from`), shablon satrlar `${…}`, massiv
  usullari (`map/filter/reduce/sort/…`), satr usullari, `Math`, `Date`, `JSON.stringify`,
  `Object.keys`. **DOM**: `document.getElementById/querySelector/write/title`,
  `element.textContent/innerHTML/style.*`, `onclick` va `addEventListener('click')`,
  `setTimeout/setInterval`, `console.log` (F12 — konsol), `alert` — bildirishnoma.
  Cheksiz sikl va chuqur rekursiyadan himoya (qadamlar soni va stek o'lchovi).
- **CSS (`css` moduli)** — `<style>`, `style=""` va tashqi `<link rel=stylesheet>`:
  teg/`.klass`/`#id`/avlod/`:hover` tanlagichlari, `@media`, `color`, `background`, `font-size` (px/em/rem/%/pt),
  `font-weight`, `text-align` (start/end/justify), `direction`, `display:none`, `visibility`, `text-decoration`; meros
  (inheritance) va brauzerning o'z uslublari; `<body>`/`<html>` yashirin bo'lsa ham qo'llanadi.
- **Rasmlar** — `<img>` HTTP yoki fayldan yuklanib, o'z dekoderlarimiz bilan ochiladi
  (PNG, JPEG, GIF, BMP, SVG…), aylantirishda to'g'ri qirqiladi; to'g'ridan-to'g'ri rasm manzili ham.
- **Fonda yuklash** — sahifa, CSS, skriptlar va rasmlar alohida yadro vazifasida (`brauzer`)
  yuklanadi: ekran qotmaydi, yuklash chizig'i va to'xtatish tugmasi bor.
- **Yuklab olish** — HTML/matn/rasm bo'lmagan fayllar `~/Yuklamalar` ga saqlanadi.

Tuzatilgan tizim xatolari (shu bosqichda topildi):
- **TCP ABBA tiqilishi**: `tcp::handle/tick` CONNS qulfini ushlab `wake_event` (SCHED)
  chaqirardi, `wait_event` esa SCHED → CONNS tartibida — ikki yadro bir-birini kutib,
  butun rejalashtiruvchi to'xtardi. Endi uyg'otish qulf bo'shatilgandan keyin.
- **ARP kutishi qulf ichida**: `tcp::connect` SYN ni CONNS qulfi ichida yuborar, ARP
  javobini esa uxlab kutardi. Endi ARP qulfdan tashqarida hal qilinadi.
- **`tcp::recv` vaqt chekloviga e'tibor bermasdi** (paket kelmasa hech kim uyg'otmasdi).
- **Yadro steki 32 → 60 KiB** (64 KiB oynada; pastki 4 KiB — qo'rg'on sahifa, `vectors.s`
  tekshiruvi yangilandi) — daraxt bo'ylab ishlovchi interpretatorlar uchun.

### Brauzer: HTTP, HTTPS va HTML — noldan

| HTTP (mahalliy server) | HTTPS — haqiqiy internet (example.com, TLS 1.3) |
|---|---|
| ![HTTP sahifa](docs/browser-http.png) | ![HTTPS sahifa](docs/browser-https.png) |

- **`net::http`** — HTTP/1.1 GET mijozi: `http://` (TCP) va `https://` (öz TLS 1.3 stekimiz:
  X25519 + ChaCha20-Poly1305 + X.509), yönaltirişlar, `chunked`, Content-Length bilan
  erta tugatiş, vaqt çeklovlari, nisbiy havolalarni yeçiş.
- **`html`** — HTML tahlilçisi: sarlavhalar, xatboşilar, tartibli/tartibsiz ro'yxatlar,
  havolalar, qalin, `kod`, `<pre>`, iqtiboslar, `<hr>`, belgilar (`&amp;` `&#NN;`),
  `<script>`/`<style>` taşlanadi.
- Manzil qatori, orqaga / yangilaş / bosh sahifa, havolani bosib ötiş, aylantiriş
  (gʻildirak, strelkalar, PgUp/PgDn, Space), holat qatori (HTTP kodi, hajm, vaqt).
- Ichki sahifalar `zamin://bosh`, `zamin://haqida`; mahalliy `.html` fayllar Fayllardan
  brauzerda oçiladi (namuna: `~/Hujjatlar/zamin.html`).

### Chizma, Soat (sekundomer, taymer) va dok menyusi

| Chizma + Taymer | Sekundomer |
|---|---|
| ![Chizma va taymer](docs/paint-clock.png) | ![Sekundomer](docs/stopwatch.png) |

- **Chizma** — qalam va öçirgiç, 3 ölçam, 10 rang, tuval 720×450; **Saqlaş** —
  PNG (öz kodlovçimiz) `~/Rasmlar/chizma-HHMMSS.png` ga.
- **Soat** — 3 bölim: analog soat, **sekundomer** (yuzdan bir soniya aniqligida, töxtatiş/
  qayta), **taymer** (30 s … 10 daq, halqa körsatkiç, tugaganda bildirişnoma).
- **Dok kontekst menyusi** (öng tugma): Körsatiş, Yangi oyna / Oçiş, Yopiş (N),
  savat uçun — Savatni böşatiş.

<img src="docs/dock-menu.png" width="420">

### Oyna yopiştiriş, sudrab tashlaş va ekran rasmi

| Yopiştiriş (çap/öng yarim) + matn muharriri | Faylni sudrab tashlaş |
|---|---|
| ![Yopiştiriş](docs/snap-editor.png) | ![Sudrab tashlaş](docs/drag-drop.png) |

- **Yopiştiriş (snap)**: oynani ekranning çap/öng çetiga sudrang — yarim ekranga,
  tepaga — toʻliq ekranga yopişadi (oldindan körinişi yoritiladi). Sarlavhani **ikki marta
  bosiş** — kattalaştiriş/qaytariş; yopiştirilgan oynani sudrasangiz — avvalgi ölçamiga qaytadi.
- **Sudrab tashlaş**: Fayllardagi elementni papkaga, yon paneldagi joyga, boşqa Fayllar
  oynasiga, ish stoli papkasiga yoki dokdagi **Savatga** sudrang (Shift — nusxalaydi).
- **Ekran rasmi**: `PrtSc` yoki Tizim → Ekran rasmi — `~/Rasmlar/ekran-YYYYMMDD-HHMMSS.png`.
  PNG **kodlovçisi noldan** yozildi: qator filtrlari (None/Sub/Up, eng yaxşisi tanlanadi),
  deflate (qatʼiy Huffman + LZ77 xesh zanjiri), CRC32, Adler-32; öz dekoderimiz bilan
  self-test orqali tekşiriladi.
- **Matn muharriri**: haqiqiy kursor (strelkalar, Home/End, PgUp/PgDn, Delete, Tab),
  siçqon bilan joylaş, aylantiriş, "Qator, ustun" körsatkiçi, saqlanmagan özgariş belgisi `*`,
  `Alt+S` — saqlaş.
  - **Bekor qiliş / qaytariş**: `Alt+Z` / `Alt+Shift+Z`, 200 qadamgaça, kursor örni bilan
    tiklanadi. Ketma-ket yozilgan söz — bitta qadam; Enter, öçiriş, joylaş — alohida qadam;
    yangi tahrir qaytariş stekini tozalaydi.
  - **Qidiruv**: `Alt+K` (`Alt+F` — oynani kattalaştiriş bilan band) — pastda "Qidir:" maydoni,
    mosliklar sariq fon bilan belgilanadi, `Enter` — keyingisi (oxiridan boşiga aylanadi),
    `Esc` — yopiş; holat qatorida `k/n moslik`. UTF-8 (ş, ö, ʼ) ustunlari belgilarda hisoblanadi.
    Mantiq sof `src/edit.rs` modulida (`EditHistory`, `find_all`) va self-testda tekşiriladi.

  ![Muharrirda qidiruv](docs/apps/editor-find.png)
  - **Matn tanlaş va tizim almaşuv buferi**: `Shift` + strelkalar / `Home` / `End` / `PgUp` /
    `PgDn` tanlaşni kengaytiradi va toraytiradi (kursor langarga qaytsa — tanlaş bekor),
    `Shift` siz harakat tanlaşni bekor qiladi; siçqon bilan sudrab tanlaş (çekkadan taşqariga
    sudralsa matn aylanadi); `Alt+A` — hammasini tanlaş. Tanlangan hudud asosiy rang (accent)
    foni bilan körsatiladi, holat qatorida `tanlangan: N belgi`. `Alt+C` — nusxa, `Alt+X` —
    kesiş, `Alt+V` — joylaş (köp qatorli ham); tanlangan matn ustiga yozilsa (yoki Enter,
    Backspace/Delete) u almaştiriladi. Kesiş, joylaş va tanlaşni almaştiriş tarixga **bitta**
    qadam bölib yoziladi (`Alt+Z` bilan bir marta qaytariladi). Bufer umumiy (`src/clip.rs`,
    spin-qulf bilan `set`/`get`): muharrirdan nusxa olingan matnni brauzer manzil qatoriga va
    `<input>` maydonlariga ham `Alt+V` bilan joylaş mumkin (yangi qatorlar boşliqqa aylanadi).
    Mantiq `src/edit.rs` da (`range_text`, `delete_range`, `insert_text`, `replace_sel`,
    `nav_select`); self-test köp qatorli tanlaş, nusxa, kesiş, joylaş, ustiga yoziş va Alt+Z ni
    ğ, ö, ç harflari bilan tekşiradi.

  ![Muharrirda köp qatorli tanlaş](docs/apps/editor-select.png)
- **Oʻzbekça harflar**: `AltGr` (öng Alt) + `s` `c` `o` `g` `'` → **ş ç ö ğ ʼ**
  (Shift bilan — Ş Ç Ö Ğ) — barça ilovalarda va terminalda.

### Kalkulyator va Tizim monitori

![Kalkulyator va Tizim monitori](docs/calc-monitor.png)

- **Kalkulyator** — siçqon yoki klaviatura (raqamlar, `+ - * / ( ) %`, `Enter`/`=`,
  `Backspace`, `C`); ifoda qavslar va ustuvorlik bilan hisoblanadi, oldingi ifoda
  displey tepasida körinadi.
- **Tizim monitori** — oxirgi 60 soniyalik CPU grafigi (rejalaştiruvçi namunalari),
  RAM/uyum/disk, barça vazifalar jadvali (PID, nomi, holati, turi, yadro raqami);
  dastur jarayonini tanlab **Tugatiş** (`task::kill`, ruxsat tekşiruvi bilan).

### Rasm va video köruvçi

| Rasm: oldingi / keyingi | Video: ijro / pauza va progress |
|---|---|
| ![Rasm köruvçi](docs/image-viewer.png) | ![Video pleer](docs/video-player.png) |

Papkada bir nechta rasm bölsa — çap/öng **strelkalar** (yoki `←`/`→`) bilan almaşadi,
pastda "2 / 4". Video oynasida **ijro/pauza** tugmasi (`Space`), kadrlar böyiça
**progress chizig'i** (bosib kerakli joyga ötiladi) va vaqt.

### Tezkor qidiruv (Alt+Space)

<img src="docs/search.png" width="420" align="right">

`Alt+Space` yoki menyu panelidagi lupa — bitta maydondan:
- **ilovalar** (nomi böyiça),
- **papka va fayllar** (uy papkasi içida, yöli bilan) — Enter mos ilovada oçadi,
- **kalkulyator**: `12*(3+4)/2` → `= 42` (+ − × ÷, qavslar, kasrlar),
- **tizim amallari**: qayta yuklaş, öçiriş.

↑/↓ — tanlaş, Enter — oçiş, Esc — yopiş, siçqon bilan ham bosiladi.

<br clear="right">

### Klaviatura yorliqlari va bildirişnomalar

| Ilova almaştirgiç (Alt+Tab) | Bildirişnomalar markazi |
|---|---|
| ![Alt+Tab](docs/switcher.png) | ![Bildirişnomalar](docs/notifications.png) |

| Yorliq | Amal |
|---|---|
| `Alt+Space` | Tezkor qidiruv (ilova, fayl, hisob) |
| `Alt+Q` | Zamin paneli (tezkor sozlamalar: övoz, tarmoq, rang, quvvat) |
| `Alt+Tab` / `Alt+Shift+Tab` | Ilova almaştirgiç — Alt qoʻyib yuborilganda tanlangan oyna faollaşadi (yashirilgani ham) |
| `Alt+W` | Faol oynani yopiş |
| `Alt+M` | Faol oynani dokka yashiriş |
| `Alt+F` | Kattalaştiriş / oldingi ölçam |
| `Alt+C` / `Alt+X` / `Alt+V` | Fayllarda: nusxa olish / kesiş / joylaş; muharrirda — tanlangan matn (tizim almaşuv buferi); brauzer manzil qatori va `<input>` da — joylaş |
| `Shift` + strelkalar / `Home` / `End`, `Alt+A` | Matn muharririda tanlaş / hammasini tanlaş |
| `F2`, `Delete` | Fayllarda: nomini özgartiriş, savatga tashlaş |
| `Alt+I` | Fayllarda: tanlangan element (yoki joriy papka) xususiyatlari |
| `Alt+S` | Matn muharririda saqlaş |
| `Alt+Z` / `Alt+Shift+Z` | Matn muharririda bekor qiliş / qaytariş |
| `Alt+K` | Matn muharririda qidiruv (`Enter` — keyingisi, `Esc` — yopiş) |
| `PrtSc` | Ekran rasmi (PNG, ~/Rasmlar) |
| `AltGr` + s/c/o/g/' | ş ç ö ğ ʼ |
| `Esc` | Menyu, bildirişnomalar paneli, Zamin paneli va almaştirgiçni yopiş |
| `Ctrl+C` | Grafik terminalda: oldingi plandagi dasturni töxtatiş (`^C`); dastur yöq bölsa — kiriş qatorini bekor qiliş va yangi taklif |
| `Ctrl+L` / `Ctrl+U` | Grafik terminalda: ekranni tozalaş (tarix yuqoriga aylantirib körinadi) / kiriş qatorini öçiriş |
| `Ctrl+D` | Grafik terminalda böş qatorda — terminal oynasini yopiş |

**Bildirişnomalar** öng yuqoridan sirpanib çiqadi (4.5 s, bosilsa yopiladi), menyu
panelidagi qoʻngʻiroq — oxirgi xabarlar tarixi ("Tozalaş" bilan). Yadroning istalgan
joyidan `gui::notify(sarlavha, matn, rang)` bilan yuboriladi. Hozir: kiriş, fayl
saqlaş, övoz qurilmasi yöqligi haqida.

### Zamin paneli (tezkor sozlamalar)

<img src="docs/panel-tezkor.png" width="640">

Yuqori menyu panelidagi **karnay**, **Wi‑Fi** yoki **batareya** belgisiga bosilganda
(yoki `Alt+Q`) öng yuqorida yumaloq burçakli panel oçiladi:

- **Övoz** — balandlik slayderi (sudraş yoki bosiş, foiz körsatkiçi) va övozsiz rejim
  tugmasi. Sozlamalar → **Övoz** bilan *bir xil* global holat işlatiladi va diskka
  saqlanadi (`ovoz=`, `ovozsiz=`): panelda 30 % qilinsa, Sozlamalarda ham, qayta
  yuklanişdan keyin ham 30 %.
- **Tarmoq** — IP manzil (`/prefiks` bilan), rejim (DHCP yoki statik; ulanmagan bölsa —
  sariq "Ulanmagan") va şlyuz; **"Tarmoq sozlamalari…"** Sozlamalar → **Tarmoq** ni oçadi
  (Sozlamalar oçiq bölsa — old planga çiqarib, şu bölimga ötadi).
- **Mavzu rangi** — 6 ta asosiy rang (Sozlamalar → Ekran bilan bir xil, saqlanadi).
- **Qulflaş / Qayta yuklaş / Öçiriş** — har biri tasdiq söraydi ("Bekor qiliş" yoki
  amal tugmasi). Qulflaş — qulf ekrani (faqat joriy foydalanuvçi, parol tekşiriladi),
  oçilgandan keyin oynalar va sessiya joyida qoladi.

Panel taşqarisiga bosilganda yoki `Esc` da yopiladi. Klaviatura: `Tab`/`Shift+Tab`,
`↑`/`↓` — elementlar böyiça fokus, slayderda `←`/`→` — övoz ±5 %, `Enter`/`Space` —
tanlaş, tasdiqda `Esc` — bekor qiliş. Matnlar uç tilli (tizim tili böyiça: özbekça
yangi alifboda, русский, English).

Holat belgilari endi sana uçun ajratilgan qat'iy joydan (eng keng sana kengligi) çapda
turadi — vaqt özgarganda siljimaydi; `scripts/agent/zgeom.py` ularni (va panel
geometriyasini) `src/gfx_font.rs` dagi şrift kengliklari orqali aniq hisoblaydi.
Sinov (`verify.sh panel`, `full` ning bir qismi): karnay belgisi → slayder 30 % →
Sozlamalar → Övoz da tugmaça 30 % joyida (`panel_vol.py`), diskda `ovoz=30`, qayta
yuklanişda 30 %, `Alt+Q` → `Tab` → `←←` bilan 20 %, panel qirralari va burçaklarida
töq piksel yöq (`check_corners.py --quick`).

### Sozlamalar → Sana va vaqt (NTP, vaqt mintaqasi)

![Sana va vaqt](docs/settings-time.png)

VPS larda apparat soati (PL031) yöq, UEFI `GetTime` esa xost soatiga bog'liq. Zamin OS endi vaqtni
**tarmoq orqali** oladi — öz SNTPv4 mijozi (`src/net/sntp.rs`, RFC 4330):

- UDP/123 ga 48 baytlik sörov; javobdagi *transmit timestamp* (1900 epoxasi, 32.32 kasr) → Unix
  vaqt, yarim aylanma keçikiş qöşiladi. 2036 era çegarasi (RFC 4330 §3) töğri işlanadi;
  stratum 0 (Kiss-o'-Death), LI=3 (sinxronlanmagan server), qisqa paket va nol vaqt rad etiladi;
- server: DHCP **option 42** bölsa — öşa, bölmasa sozlamadagi nom (standart `pool.ntp.org`, DNS
  orqali). Internet yöq muhitda sörov ~3 s da jim tugaydi — tizim osilib qolmaydi;
- vaqt manbalari tartibi: **PL031 → NTP → UEFI**; muvaffaqiyatli sinxronlaşdan keyin har soatda,
  xatoda 5 daqiqada qayta urinadi. Jurnal: `[ntp ] vaqt sinxronlandi: … UTC (stratum 2)`.

Sozlamalarda yangi **Sana va vaqt** bölimi: "Avtomatik (NTP)" almaştirgiçi, NTP server maydoni
(Enter — saqlaş va darhol sinxronlaş), vaqt mintaqasi `‹ UTC+5 (Toşkent) ›` (UTC−12 … UTC+14,
:30/:45 li mintaqalar bilan), "Hozir sinxronlaş" tugmasi va joriy holat (vaqt, manba, oxirgi
sinxronlaş). Hammasi diskka (`ntp=`, `ntp_server=`, `mintaqa=`) yoziladi; panel soati darhol
yangilanadi.

`verify.sh vaqt` (full içida): VPS yölida (UEFI + ACPI, PL031 yöq) xostdagi soxta SNTP server
(`scripts/agent/fake_ntp.py`, mehmon uçun 10.0.2.2) bilan sinxronlaş (2030-01-01 00:00 UTC),
mintaqa va server GUI dan özgartirilib diskda tekşiriladi.

### Qulf ekrani

![Qulf ekrani](docs/lockscreen.png)

Fon rasmi (xiralashtirilgan), katta soat va toʻliq sana, shishasimon kiriş kartasi.

### Ilovalar

| Fayllar | Terminal |
|---|---|
| ![Fayllar](docs/apps/files.png) | ![Terminal](docs/apps/terminal.png) |
| Yon panel (Joylar), orqaga tugmasi va yöl, katta ikonali grid. Rasmlar uçun **haqiqiy eskizlar** (PNG/GIF/SVG — öz dekoderlarimiz bilan). | Haqiqiy EL0 jarayoni bilan quvur orqali bogʻlangan. Rangli prompt (`user@zamin` — yashil, yöl — koʻk), blok kursor. |

| Sozlamalar | Brauzer |
|---|---|
| ![Sozlamalar](docs/apps/settings.png) | ![Brauzer](docs/apps/browser.png) |
| Bölimlar ro'yxati va tizim maʼlumoti (versiya, foydalanuvçi, xotira, ekran). | Manzil qatori va boşlang'iç sahifa (tarmoq qatlami tayyorlanmoqda). |

| Musiqa pleeri | Boşqotirma |
|---|---|
| ![Pleer](docs/apps/music.png) | ![Boşqotirma](docs/apps/puzzle.png) |
| Muqova, nom, format maʼlumoti, normallaşgan toʻlqin (ijro qilingan qismi yashil), ijro tugmasi. MP3/OGG/FLAC/WAV/AIFF. | 15 ta raqamli plitka öyini: siçqon (qator/ustun böylab bir nechtasini suradi) yoki strelkalar; yurişlar va vaqt hisobi, har doim yeçiladigan aralaştiriş. |

Barça skrinshotlar QEMU da (virtio-gpu) QMP `screendump` orqali olingan — haqiqiy render.
Dizayn namunasi: [`docs/design-mockup.png`](docs/design-mockup.png).

## Işga tuşiriş

```bash
# Talablar: rustup, qemu-system-aarch64
rustup target add aarch64-unknown-none-softfloat   # rust-toolchain.toml buni avtomatik qiladi
cargo run                                # QEMU virt maşinasida işga tuşadi
```

`cargo run` disk obrazini (`target/zamin-disk.img`, 32 MiB) birinçi marta özi yaratadi —
unda tizim sozlamalari saqlanadi.

Işga tuşgaç **Zamin terminali** oçiladi (`zamin>`). `yordam` buyruqlar röyxatini
körsatadi, `öçir` (yoki `ochir`) tizimni öçiradi. Majburan çiqiş: `Ctrl+A`, keyin `X`.

## UEFI yuklaniş (VPS: BOOTAA64.EFI)

Yadro tasvirining özi UEFI ilovasi böla oladi — Netcup ARM VPS kabi UEFI firmware'li
maşinalar uçun. `scripts/efi/mkesp.sh` ELF yadrodan **PE32+/COFF** fayl (`BOOTAA64.EFI`)
va uni `EFI/BOOT/` ga joylagan **FAT32** disk obrazini yasaydi (faqat Python standart
kutubxonasi — mtools/mkfs kerak emas):

```bash
cargo build && scripts/efi/mkesp.sh          # → target/BOOTAA64.EFI, target/zamin-esp.img
truncate -s 256M target/vps-disk.img
qemu-system-aarch64 -machine virt,gic-version=3 -cpu max -m 1G -smp 4 -nographic \
    -bios /usr/share/qemu-efi-aarch64/QEMU_EFI.fd \
    -drive file=target/zamin-esp.img,if=none,format=raw,id=esp -device virtio-blk-pci,drive=esp \
    -drive file=target/vps-disk.img,if=none,format=raw,id=d -device virtio-blk-pci,drive=d \
    -device virtio-rng-pci -nic user,model=virtio-net-pci
```

Qanday işlaydi:

- **EFI stub** (`src/efi.rs`): PE sarlavhasi tasvir bazasini yadro bağlangan manzildan
  64 KiB oldinga qöyadi va relokatsiyalarni "olib taşlangan" deb belgilaydi — firmware
  yadroni aynan `0x4020_0000` ga yuklaydi, kod özgarişsiz işlaydi.
- `efi_main`: EFI konfiguratsiya jadvalidan **DTB** ni oladi; DTB bölmasa (EDK2 ACPI
  rejimida uni bermaydi) — **ACPI** jadvallaridan (MADT → GIC, SPCR → UART, MCFG → PCIe,
  FADT → PSCI usuli) kiçik DTB yasaydi. Keyin **xotira xaritasi** öqiladi (runtime, ACPI,
  band hududlar frame allokatoriga "band" deb uzatiladi), `ExitBootServices`, keş
  tozalanadi, MMU öçiriladi va odatiy `_start` ga ötiladi (x0 = DTB).
- **ACPI zaxira yöli** (`src/acpi.rs`): ba'zi VPS UEFI lari faqat ACPI beradi. RSDP (EFI
  config table, `ACPI_20_TABLE_GUID`) → **XSDT** (yoki eski RSDT), har jadval checksum
  bilan tekşiriladi:
  - **MADT** — GICD, GICR (yoki har GICC dagi redistributor manzillaridan), GICv2 uçun GICC,
    yoqilgan **CPU lar va ularning MPIDR lari**;
  - **GTDT** — generic timer uzilişlari (xavfsiz/NS EL1, virtual, EL2 GSIV + bayroqlar);
  - **SPCR** — seriya port (PL011/SBSA UART manzili va GSIV);
  - **MCFG** — PCIe ECAM manzili va şinalar oraliği; **FADT** — PSCI usuli (HVC/SMC).

  Ulardan yasalgan DTB da `/cpus/cpu@MPIDR` va `/timer` (`arm,armv8-timer`) tugunlari ham bor:
  yadro taymer INTID ni `/timer` dan, PSCI `CPU_ON` maqsadlarini `/cpus` dan oladi (ikkalasi
  `-kernel` DTB sida ham işlaydi). Jurnalda qisqa hisobot: `ACPI: RSDP v2 → XSDT: …`,
  `ACPI MADT: …`, `ACPI GTDT: …`, `ACPI SPCR: …; MCFG: …`.
- **Haqiqiy sana va vaqt** (`src/timer.rs`, `src/efi.rs`): ACPI yölida DTB yaşirilgani uçun
  PL031 topilmaydi, şuning uçun `efi_main` ExitBootServices dan oldin
  `RuntimeServices->GetTime` ni çaqiradi, `EFI_TIME` ni Unix soniyalarga aylantiradi
  (`time::civil_to_unix`) va şu paytdagi ARM taymer hisoblagiçi (`CNTPCT`) bilan birga
  saqlaydi. Manba tartibi: **PL031** (DTB dagi `arm,pl031`) → **UEFI** vaqti + hisoblagiç
  ösişi → 0. Jurnalda: `Vaqt manbai: UEFI, 2026-11-24 01:35:03 UTC` (EDK2 `acpi=off` da
  ham PL031 ni özi egallaydi — UEFI tanlanadi). Fayl vaqtlari, TLS sertifikat muddati va
  panel soati şundan oladi. Self-test: kabisa yil, 2038/2106 dan keyin, oy oxiri, xato sanalar.
- Qattiq yozilgan manzillar endi **DTB dan**: UART (`arm,pl011`), GIC (v2 yoki v3), RAM
  boşi/hajmi, PCIe ECAM.
- **GICv3** (`src/gic.rs`): distributor + har yadroning redistributori, `ICC_*` tizim
  registrlari, SGI (`ICC_SGI1R_EL1`). GICv2 ham işlaydi — versiya DTB dan tanlanadi.
  Taymer (PPI 30), seriya klaviatura (PL011 SPI, `IROUTER` orqali 0-yadroga) va SMP
  "qayta rejalaştir" SGI si ikkala versiyada ham işlaydi; yangi self-test
  `[test] SGI: … (GICvN)` boşqa barça yadrolar dasturiy uzilişni olganini tekşiradi.
- **PCIe / virtio-pci** (`src/drivers/pci.rs`, `virtio.rs`): ECAM orqali sanaş, zamonaviy
  virtio-pci (common/notify/isr/device capability lari), INTx uzilişlari. Birinçi 1 GiB dan
  taşqaridagi qurilmalar (ECAM `0x40_1000_0000`, 64-bit BAR lar) `mmu::ioremap` bilan
  yadro VA oynasiga xaritalanadi. Firmware bölmasa (`-kernel`), BAR lar DTB `ranges` dan
  tayinlanadi. PCI orqali: **disk, tarmoq, GPU, rng, klaviatura/planşet**
  (virtio-input-pci, hodisalar sörov orqali); övoz hozirça faqat virtio-mmio.
- **USB kiriş: xHCI + HID** (`src/drivers/xhci.rs`, `usb_hid.rs`): Netcup kabi libvirt/KVM
  VPS lar VNC klaviatura/siçqonçasini köpinça virtio-input emas, `qemu-xhci` + `usb-kbd` +
  `usb-tablet` orqali beradi. xHCI PCI sanovidan (sinf `0x0C0330`, BAR0 MMIO) topiladi:
  HCRST, DCBAA, buyruq halqasi, hodisa halqasi + ERST, port reset, Enable Slot / Address
  Device, deskriptorlar, Configure Endpoint (interrupt-IN), SET_CONFIGURATION,
  SET_PROTOCOL(boot) va SET_IDLE. Uzilişlar işlatilmaydi — hodisa halqasi sörov bilan
  öqiladi. Klaviatura boot hisoboti (8 bayt) sof funksiya `hid_report_diff(prev, cur)`
  orqali Linux `KEY_*` kodlariga aylanadi (yangi tugma — bosiş, yöqolgani — böşatiş,
  uşlab turiş — hodisa yöq); planşet X/Y 0..32767 va tugmalar — virtio-tablet hodisalari.
  Ular virtio-input bilan **bir navbatda** (`input::poll`) keladi, GUI farqni bilmaydi.
  Jurnalda: `xHCI: 8 port, usb-kbd, usb-tablet`; self-test `[ok] USB HID: …`
  (modifikatorlar, 6 tugmali rollover, böşatiş, planşet şkalasi).
- **GOP zaxira ekrani** (`src/drivers/fb.rs`): VPS virtio-gpu bermasa (masalan `ramfb`
  yoki firmware GOP ni boşqa displey bilan bergan bölsa) ekran endi qora qolmaydi.
  `efi_main` ExitBootServices dan **oldin** `LocateProtocol(EFI_GRAPHICS_OUTPUT_PROTOCOL)`
  çaqiradi, 1920x1200 gaça eng katta chiziqli rejimni tanlaydi (`SetMode`) va
  `FrameBufferBase/Size`, `HorizontalResolution`, `VerticalResolution`, `PixelsPerScanLine`,
  `PixelFormat` (RGBX/BGRX, 32 bpp bitmask ham) ni bootinfo ga yozadi; framebuffer RAM içida
  bölsa — frame allokatori uçun band qilinadi. Ekran tanlaş (`gfx::init`): **avval
  virtio-gpu, bölmasa GOP**. Interfeys bir xil: çiziş ichki buferga, `flush` uni qator
  qadami (stride) va kanal tartibi böyiça framebufferga köçiradi (RAM dagi framebuffer —
  keş `dc cvac` bilan tozalanadi; RAM dan taşqaridagi — `mmu::ioremap`, Device). Jurnalda:
  `GOP: 1024x768, format BGRX, …` va `[gpu ] UEFI GOP: 1024x768 ish stoli çizildi`.
- **CPU mosligi** (`src/cpuid.rs`): yadro faqat ARMv8.0 asosiga tayanadi — PAN, RNDR va GICv3
  tizim registrlari ID registrlari böyiça tekşirilib yoqiladi, atomiklar LDXR/STXR (LSE şart
  emas). Yuklanişda `ID_AA64*` hisoboti: `CPU: MIDR 0x414fd0c1 (Neoverse-N1), ID_AA64: PAN ha,
  LSE ha, RNDR yöq, PAuth yöq, BTI yöq, MTE yöq, …` — Netcup ARM xostlari (Ampere Altra,
  Neoverse-N1) va QEMU `-cpu max` da bir xil kod işlaydi.
- **Birinçi sozlaş VNC dan**: sozlaş ustasi seriya konsolda işlaydi; grafik ekranda endi
  konsolning oxirgi qatorlari körinadi va grafik klaviatura (virtio-input yoki USB)
  bosişlari seriya kirişiga uzatiladi — VNC orqali ham sozlaşni tugatiş mumkin.
- Eski yöl (`-kernel`, GICv2, virtio-mmio) özgarmadi.

Sinov: `scripts/agent/verify.sh vps` (ESP yasaydi, `virt,gic-version=3` + QEMU_EFI.fd
bilan yuklaydi; virtio-blk/net/rng/gpu/keyboard/tablet-pci). Til tanlaş ekranida seriya
port orqali "3" yuboriladi — "First-time setup" çiqişi GICv3 da klaviatura uzilişi
işlaşini isbotlaydi; GICv3, taymer, SGI, PCI disk uzilişi va 2 ta virtio-input qurilma
tekşiriladi (virtio-net/gpu/rng-pci ham). Uç xil konfiguratsiya: **ACPI + GICv3, 4 CPU**
(EDK2 ACPI berganda DTB ni yaşiradi — Netcup ga öxşaş), **ACPI + GICv2, 2 CPU** (MADT GICC
yöli) va **`acpi=off`** (UEFI + DTB). ACPI rejimida MADT/GTDT/SPCR/MCFG hisobot qatorlari va
CPU soni tekşiriladi. Törtinçi konfiguratsiya — **USB kiriş** (`scripts/agent/vps_usb.py`):
virtio-keyboard/tablet-pci örniga `-device qemu-xhci -device usb-kbd -device usb-tablet`;
til tanlaş ekraniga QMP `send-key` ("3", Enter) va `input-send-event` (abs X/Y + çap
tugma) yuboriladi — "First-time setup" çiqişi va siçqonça bosişi (koordinata ekranga
töğri şkalalangan) tekşiriladi, surat `docs/vps-usb.png`. `verify.sh full` ham uni işlatadi.
Beşinçi — **`-cpu neoverse-n1`** (ACPI + GICv3, 4 CPU): til tanlaş ekranigaça yetadi,
self-testlar `[ok]`, `ID_AA64*` hisobotida Neoverse-N1 va RNDR/PAuth/BTI/MTE yöqligi
tekşiriladi. Oltinçi — **GOP zaxira ekran** (`scripts/agent/vps_gop.py`): UEFI + ACPI + GICv3,
**virtio-gpu yöq**, `-device ramfb` + USB klaviatura/planşet; jurnalda `GOP: WxH, format …`,
QMP `screendump` ölçami GOP ga teng va bir rangli emas (piksellar xilma-xilligi
tekşiriladi), USB dan "3" + Enter sozlaşni özgartiradi; surat `docs/vps-gop.png`.

![VPS: USB klaviatura/planşet orqali birinçi sozlaş](docs/vps-usb.png)

![VPS: virtio-gpu siz — UEFI GOP (ramfb) framebufferida til tanlaş ekrani](docs/vps-gop.png)

`scripts/agent/verify.sh pci` — UEFI siz yöl: `-kernel` bilan GICv2 va GICv3 da faqat
virtio-*-pci qurilmalar. ECAM DTB dagi `pci-host-ecam-generic` dan öqiladi, BAR lar
`ranges` dan tayinlanadi, disk INTx uzilişi, tarmoq, GPU, klaviatura/planşet va rng
tekşiriladi. `verify.sh full` buni ham işlatadi.

### Quvvat tugmasi: muloyim öçiriş (Netcup SCP "Shutdown (ACPI)")

Netcup SCP dagi **Shutdown (ACPI)**, libvirt `virsh shutdown` va QEMU QMP `system_powerdown`
QEMU virt da quvvat tugmasi hodisasini yuboradi. Zamin uni ikki yöl bilan qabul qiladi
(`src/drivers/pwrbtn.rs`):

- **ACPI** (UEFI + ACPI jadvallari): **Generic Event Device** — `src/acpi.rs` FADT dagi
  `X_DSDT` orqali DSDT AML ni öqiydi, `Name (_HID, "ACPI0013")` dan keyin `_CRS` dagi
  kengaytirilgan uziliş deskriptoridan (0x89) **GSIV** ni va `OperationRegion (…, SystemMemory, …)`
  dan hodisa registri **MMIO** manzilini oladi (topilmasa — QEMU virt ning maʼlum manzili
  `0x9080000`, GSIV 41). Uziliş GIC da fronti böyiça (edge) sozlanadi; registr öqilganda
  tozalanadi, bit 1 — quvvat tugmasi.
- **DTB** (`-kernel` yoki UEFI + `acpi=off`): `/gpio-keys` dagi `linux,code = KEY_POWER`
  tugmasining `gpios` oyoği (QEMU: 3) **PL061 GPIO** (`arm,pl061`) da kiriş, kötariluvçi
  front böyiça uziliş qilib sozlanadi.

Jurnalda: `Quvvat tugmasi: GED @0x9080000, GSIV 41 (DSDT ACPI0013)` yoki
`Quvvat tugmasi: PL061 GPIO @0x9030000, oyoq 3 (gpio-keys KEY_POWER), GSIV 39`.
Uziliş işlovçisi faqat belgi qöyadi; `quvvat` yadro oqimi (`src/power.rs`) GUI ga
"Öçirilmoqda…" bildirişnomasini yuboradi, **ZaminFS** ni va sozlamalarni diskka yozadi
(`Quvvat: disk sinxronlandi (…)`), keyin **PSCI SYSTEM_OFF** — QEMU özi çiqadi (kod 0).

Sinov — `scripts/agent/vps_power.py` (`verify.sh full` işlatadi): har ikki yölda sozlaş ustasi
seriya port orqali tugatiladi, `~/quvvat.txt` yoziladi, QMP `system_powerdown` yuboriladi —
jurnalda `Quvvat tugmasi bosildi` va `disk sinxronlandi`, QEMU 15 s içida kod 0 bilan çiqadi;
qayta yuklanişda sozlamalar diskdan öqiladi, parol bilan ZaminFS tiklanadi va fayl butun.

### VPS disk obrazi (GPT: ESP + Zamin bölimi)

`scripts/vps/obraz.sh` bitta **GPT raw obraz** yasaydi (standart 2 GiB, siyrak fayl):
1-bölim — **ESP** (FAT32, `EFI/BOOT/BOOTAA64.EFI`), 2-bölim — **Zamin maʼlumot bölimi**
(tur GUID `7A616D69-6E00-4F53-9A4D-494E44534B31`). Yadro tizim diskini tanlaganda GPT ni
öqiydi (`src/drivers/virtio_blk.rs`: sarlavha va jadval CRC32), Zamin bölimini topadi va
sozlamalar, hisoblar va ZaminFS ni faqat şu bölim içida saqlaydi (barça sektor raqamlariga
bölim boşi qöşiladi). Zamin bölimisiz begona GPT disklarga yozilmaydi; eski `ZAMINDSK`
butun-disk yöli özgarmadi. Self-test: `[ok] GPT: …` (6 sinov: töğri jadval, begona GPT,
buzilgan sarlavha/jadval CRC, böş disk, siğimdan çiqqan bölim).

```bash
scripts/vps/obraz.sh --release --xz           # → target/zamin-vps.img (+ .xz, .sha256)
```

Netcup ga örnatiş (Rescue tizimidan `yoz.sh` bilan `dd` — ikki marta tasdiq söraydi va
bölimni butun diskka kengaytiradi; yoki panel orqali öz obrazini yuklaş) — batafsil:
[`scripts/vps/README.md`](scripts/vps/README.md).

Sinov: `scripts/agent/verify.sh obraz` — `virt,gic-version=3`, UEFI (QEMU_EFI.fd yoki AAVMF
pflash), faqat virtio-*-pci; GPT bölimi, grafik ekran, DHCP, sozlaş ustasi → sozlamalar
bölimga yoziladi (MBR, ikkala GPT sarlavhasi va ESP butun) → qayta yuklanişda öqiladi.

**SCSI disk kontrolleri (virtio-scsi).** Netcup SCP da disk kontrolleri "SCSI" tanlansa,
QEMU `virtio-scsi-pci` + `scsi-hd` beradi. `src/drivers/virtio_scsi.rs` — virtio 1.x zamonaviy
PCI (`0x1af4:0x1048`, eski `0x1004`), controlq/eventq/requestq; nişonlar va LUN 0 dan boşlab
skanerlaş: INQUIRY, TEST UNIT READY (UNIT ATTENTION tozalanadi), READ CAPACITY(10) → (16),
READ/WRITE(10), 2^32 sektordan katta diskda (16), yozişdan keyin SYNCHRONIZE CACHE. Har bir LUN
virtio-blk bilan bir xil blok qurilma interfeysi orqali GPT/ZaminFS va FAT ga beriladi (tizim
diski uziliş orqali, FAT — sörov bilan). Jurnal: `virtio-scsi: LUN 0, N sektor …`,
`[disk] virtio-scsi: … MiB`. Self-test: `[ok] virtio-scsi CDB: …` (READ/WRITE(10)/(16) LBA va
uzunlik maydonlari, LUN manzili, sense kaliti). Sinov: `verify.sh vps` → `vps-scsi` (GPT obrazi
scsi-hd da: GPT bölimi, sozlaş ustasi diskka yozadi, qayta yuklanişda öqiladi).

![VPS obrazi: UEFI + GICv3 + virtio-pci](docs/vps-boot.png)

## VPS ga örnatiş

Zamin OS ARM64 VPS da (masalan, **Netcup VPS ARM G12**) öz yadrosi bilan, Linux siz
işlaydi. Talablar: **AArch64** (ARMv8.0 dan; Neoverse-N1/Ampere sinovdan ötgan), **UEFI**
firmware (EDK2/AAVMF), **virtio** disk (virtio-blk yoki SCSI: virtio-scsi) va tarmoq (PCI orqali), GICv2 yoki GICv3; DTB yoki
ACPI. Ekran: **virtio-gpu**, u bölmasa — firmware bergan **UEFI GOP** chiziqli framebufferi
(masalan `ramfb`; 32 bpp RGBX/BGRX); ikkalasi ham bölmasa — faqat seriya konsol. Avval VPS ni tekşirib olish mumkin (faqat
öqiydi): `bash scripts/vps/tekshir.sh`.

1. **Obrazni yasang** (öz kompyuteringizda):

   ```bash
   scripts/vps/obraz.sh --release --xz    # → target/zamin-vps.img, .img.xz, .sha256
   scripts/agent/verify.sh obraz          # ixtiyoriy: QEMU da Netcup ga öxşaş sinov
   ```

2. **Rescue tizimini yoqing**: Netcup SCP → serveringiz → Media → Rescue System. Server
   Debian live bilan qayta yuklanadi; panel bergan parol bilan `ssh root@<IP>`.
3. **Diskka yozing** (`lsblk` — odatda `/dev/vda`). **Diskdagi hamma narsa öçiriladi!**

   ```bash
   bash yoz.sh zamin-vps.img.xz /dev/vda --sha256 <summa>   # obrazni scp bilan yuklab
   bash yoz.sh https://<obraz manzili>/zamin-vps.img.xz /dev/vda
   ```

   Skript GPT, disk hajmi va ulanmaganini tekşiradi, ikki marta tasdiq söraydi, `dd` bilan
   yozadi, zaxira GPT ni disk oxiriga köçiradi va Zamin bölimini butun diskka kengaytiradi.
4. **Rescue ni öçirib, qayta yoqing.** SCP → Screen (VNC) da Zamin OS ekrani: birinçi
   yuklanişda til, ism, login va parol sozlanadi; tarmoq DHCP bilan avtomatik ulanadi.
5. **Ortga qaytiş**: SCP → Media → Images dan istalgan rasmiy Linux obrazini qayta örnating.

Panel orqali öz obrazini yuklaş (B usul), muammolarni hal qiliş va diskni öçirmaydigan
muqobil yöl (`ornat.sh`, Linux ustida QEMU + noVNC) — [`scripts/vps/README.md`](scripts/vps/README.md).

![Zamin OS 0.0.31: release VPS obrazi — sozlamalar Zamin bölimidan öqilgan, kiriş ekrani](docs/vps-0.0.31.png)

## Birinçi işga tuşiriş

Tizim birinçi marta yoqilganda **birinçi sozlaş** boşlanadi:

1. **Til** — özbekça, русский yoki English. Tanlangan til butun tizimga qöllanadi:
   xabarlar, buyruqlar yordami va **tizim papkalari nomlari** ham.
2. **Töliq ism** — masalan, "Abbosjon Dev".
3. **Foydalanuvçi nomi (login)** — ismdan avtomatik taklif qilinadi ("Аббосжон" → `abbosjon`).
4. **Parol** — ikki marta, ekranda yaşirin (`*`).

Sozlamalar diskka yoziladi. Keyingi yuklanişlarda faqat parol söraladi.

## Xavfsizlik va şifrlaş

- **ZaminFS 2** — diskdagi bloklarga asoslangan fayl tizimi, töliq şifrlangan:
  - 4 KiB bloklar, har biri alohida ChaCha20-Poly1305 bilan (har yozuvda yangi nonce);
  - autentifikatsiyalangan daraxt: superblok → metadata → maʼlumot bloklari (nonce va blok raqami
    yuqori darajada saqlanadi) — blokni özgartiriş, köçiriş yoki eski nusxasini qaytariş aniqlanadi;
  - copy-on-write: bloklar joyida qayta yozilmaydi, superblok A/B navbatma-navbat almaştiriladi —
    tok qaysi payt öçmasin, oxirgi butun holat saqlanadi; yangisi buzilsa — oldingisi oçiladi;
  - faqat özgargan bloklar yoziladi; katta fayllar (256 MiB gaça) xotiraga töliq yuklanmaydi,
    kerakli bloklar diskdan öqiladi, keş töla bölsa çiqariladi;
  - metadata: egasi, ruxsatlar, yaratilgan/özgartirilgan vaqt (RTC dan);
  - fayllar har 2 soniyada, `saqla` bilan yoki öçirişdan oldin saqlanadi; diskni oçib bölmasa,
    ustidan heç narsa yozilmaydi.
- **Kalitlar** — har bir hisobga tasodifiy 256-bitli asosiy kalit. U paroldan PBKDF2-HMAC-SHA256
  (300 000 takror) bilan olingan kalit orqali "öralib" saqlanadi. Parol heç qayerda saqlanmaydi;
  parol özgarganda maʼlumotlar qayta şifrlanmaydi; `tiklaş` kalitni öçiradi — maʼlumotlar abadiy oçilmaydi.
- **Kriptografiya noldan** — SHA-256, HMAC, PBKDF2, ChaCha20, Poly1305; har yuklanişda standart
  test vektorlari bilan tekşiriladi.
- **Tasodifiy sonlar** — ChaCha20 asosidagi CSPRNG; manbalar: virtio-rng, RNDR (bölsa), taymer tebranişi.
- **Kiriş** — notöğri paroldan keyin kutiş ikki baravar östiriladi (eng köpi 30 s).
- **Yadro xotirasi himoyasi**:
  - **W^X + WXN** — yadro kodi yozilmaydi, yoziladigan xotira (apparat darajasida) bajarilmaydi;
  - **PAN** — yadro foydalanuvçi xotirasiga faqat `uaccess` nusxalaş funksiyalari orqali tegadi;
    har bir manzil sahifa jadvali böyiça tekşiriladi va yadro buferiga nusxalanadi (TOCTOU yöq);
  - **Qörğonli yadro steklari** — har bir stek 64 KiB oynaning yuqori yarmida, pastki yarmi
    xaritalanmagan. Töliş istisno vektorida aniqlanadi (registrlarni buzmasdan), favqulodda stekka
    ötiladi va faqat aybdor oqim tugatiladi;
  - **Böşatilgan xotira nollanadi** — kalitlar va maʼlumotlar boşqa jarayonga ötmaydi;
  - **ASLR** — har bir dasturning steki va heapʼi tasodifiy manzilda.
- Har yuklanişda bu himoyalar ham tekşiriladi (`[test]` qatorlari).
- `xavfsizlik` buyruği himoya holatini körsatadi. PAN va RNDR uçun `-cpu max` kerak
  (`cargo run` şuni işlatadi); eski protsessorlarda bular avtomatik öçiriladi.

| Rol | özbekça | русский | English |
|---|---|---|---|
| Dasturlar | `/dasturlar` | `/программы` | `/programs` |
| Tizim | `/tizim` | `/система` | `/system` |
| Uy | `/uy/<login>` | `/дом/<login>` | `/home/<login>` |
| Hujjatlar | `Hujjatlar` | `Документы` | `Documents` |
| Yuklamalar | `Yuklamalar` | `Загрузки` | `Downloads` |
| Rasmlar | `Rasmlar` | `Изображения` | `Pictures` |
| Musiqa | `Musiqa` | `Музыка` | `Music` |

Tizim papkalari joriy tilda körsatiladi, lekin uç tildagi istalgan nomi bilan topiladi —
şuning uçun dasturlardagi yöllar (`/dasturlar/salom`) har qanday tilda işlaydi.
`~` — joriy foydalanuvçining uy papkasi (`~/Hujjatlar`).

Hisob buyruqlari: `kimman` (kimligingiz), `parol` (parolni özgartiriş),
`tiklaş` (sozlamalarni öçirib, birinçi sozlaşga qaytiş).

## Köp yadrolilik (SMP)

Zamin OS protsessorning barça yadrolarini işlatadi (`cargo run` — 4 ta yadro, eng köpi **8 ta**):

- birinçi yadro tizimni tayyorlab, qolganlarini PSCI `CPU_ON` bilan uyğotadi; har bir yadro öz
  MMU, PAN, istisnolar vektori, GIC interfeysi va taymerini sozlaydi;
- rejalaştiruvçi umumiy: istalgan tayyor vazifa istalgan böş yadroda işlaydi. Vazifa konteksti
  töliq saqlanmaguncha (`on_cpu`) uni boşqa yadro ola olmaydi; tozalaş ham şundan keyin;
- uxlaş/uyğotiş şarti rejalaştiruvçi qulfi ostida tekşiriladi — yöqolgan uyğotiş bölmaydi;
- yangi vazifa tayyor bölganda uxlab yotgan yadrolar SGI bilan darhol uyğotiladi;
- har bir yadroning öz yuklaniş va favqulodda steklari (qörğon qoidasi bilan);
- konsol qulfi — bir neçta yadro yozsa ham qatorlar aralaşmaydi.

`jarayonlar` buyruği har bir işlayotgan vazifa qaysi yadroda ekanini (CPU) körsatadi.

### Katta VPS: 8 GiB RAM va 8 vCPU

Netcup ARM VPS larida bir neçta GiB RAM va 4–8 vCPU böladi. `verify.sh vps` ularni
UEFI + ACPI + GICv3 da `-m 8G -smp 8` bilan ham tekşiradi:

- 8 ta yadro: har biriga öz yuklaniş va favqulodda steki (`linker.ld`), qörğon qoidasi
  (`arch/vectors.s`, `and #7`), `task::MAX_CPUS = 8`; MADT dagi 8 ta MPIDR PSCI `CPU_ON` bilan
  uyğotiladi, SGI barçasiga yetadi;
- 8 GiB: jurnalda `[mem ] RAM: 0x40000000..0x240000000 (8192 MiB)`; RAM 1 GiB bloklar bilan
  xaritalanadi, sahifa bitmapi (8 GiB uçun 256 KiB) yadrodan keyin — lekin EFI runtime / ACPI
  band hududlari ustiga **tuşmaydi** (`frame::bitmap_place`);
- self-test 4 GiB dan yuqoridagi fizik sahifani ajratib, unga yozib/öqib, böşatadi (nollanadi):
  `[ok] frame allokatori: 4 GiB dan yuqoridagi sahifa 0x23ffff000 …`.

## Tarmoq

To'liq TCP/IP stegi — noldan yozilgan (QEMU SLIRP user-net bilan sinaldi):

- **virtio-net** drayveri (eski v1 va modern v2); qabul uzilişlar orqali, jönatiş sinxron;
- **Ethernet → ARP → IPv4**, **IPv6** (NDP, SLAAC, ICMPv6); **ICMP** (ping), **UDP**, **TCP** (mijoz va server: ulaniş, tinglaş/qabul qiliş, jönatiş, oliş, yopiş);
- **DHCP** mijozi — yuklanişda avtomatik IP, gateway va DNS oladi;
- **statik IPv4** — Sozlamalar → Tarmoq → "Qölda" (IP, niqob, şlyuz, DNS) diskka saqlanadi;
  yuklanişda DHCP ötkazib yuboriladi, jurnalda `tarmoq: statik 10.0.2.15/24, …`, şlyuzga
  ping va DNS natijasi; on-link bölmagan şlyuz (`/32`, VPS) ham işlaydi
  (mantiq: `src/net/ipcfg.rs` — `parse_ipv4`, `validate_static`, self-test
  `[ok] tarmoq sozlamalari`; sinov: `verify.sh tarmoq`);
- **IPv6 asosi** (`src/net/ipv6.rs`): MAC dan EUI-64 böyiça **link-local** (`fe80::5054:ff:fe12:3456`),
  **NDP** — Neighbor Solicitation/Advertisement (qöşnilar keşi, DAD sörovlariga javob),
  Router Solicitation → **Router Advertisement**: prefiks (A bayrog'i, /64) → **SLAAC** manzil
  va standart şlyuz (router link-local manzili); **statik IPv6** (manzil/prefiks + şlyuz,
  Sozlamalar → Tarmoq, diskka saqlanadi); **ICMPv6 echo** (sörov va javob), nazorat summasi
  psevdo-sarlavha bilan. MLD yuborilmaydi — kadrlar MAC böyiça dasturiy filtrlanadi:
  özimizniki, `33:33:00:00:00:01` va solicited-node `33:33:ff:xx:xx:xx` (manzillarimiz).
  Jurnal: `IPv6: link-local …`, `IPv6: SLAAC fec0::…/64, şlyuz fe80::2 (RA)`. Self-test
  `[ok] IPv6: …` (EUI-64, solicited-node, ICMPv6 summasi ma'lum vektorga teng, NA tahlili,
  RA prefiksi, RFC 5952 matn formati); sinov: `verify.sh ipv6` — QEMU
  `-netdev user,ipv4=on,ipv6=on` (faqat `ipv6=on` yozilsa QEMU IPv4 ni öçiradi!),
  `ping fec0::2` va `ping fe80::2` javob oladi, IPv4 ping ham ötadi;
- **DNS** mijozi — domen nomidan IP;
- dasturlar: `tarmoq` (holat: rejim DHCP/statik, IP/prefiks, niqob, şlyuz, DNS), `ping` (IPv4,
  domen yoki IPv6: `ping fec0::2`), `yukla` (HTTP sahifa).

```
abbosjon@zamin:~> tarmoq
  MAC:      52:54:00:12:34:56
  Rejim:    statik (qölda)
  IP:       10.0.2.15/24
  Niqob:    255.255.255.0
  Gateway:  10.0.2.2
  DNS:      10.0.2.3
abbosjon@zamin:~> ping 10.0.2.2
  10.0.2.2 seq=0 vaqt=9 ms ... 4/4 javob
abbosjon@zamin:~> ping fec0::2                 # IPv6: NDP + ICMPv6 echo
PING fec0::2
  fec0::2 seq=0 vaqt=12 ms ... 4/4 javob
abbosjon@zamin:~> yukla example.com /          # DNS → TCP → HTTP
```

**TLS 1.3 (HTTPS)** — noldan: X25519 kalit almaşinuvi, ChaCha20-Poly1305, HKDF-SHA256.
`yukla -s host /` şifrlangan HTTPS söröv yuboradi (Cloudflare TLS 1.3 serverida sinaldi).
OGOHLANTIRIŞ: sertifikat hali tekşirilmaydi (MITM dan himoya yöq) va faqat bitta şifr
to'plami (TLS_CHACHA20_POLY1305_SHA256) qöllanadi.

### TCP server va `veb` — HTTP fayl serveri

Yadro TCP stegi endi **server tomonini** ham biladi (`src/net/tcp.rs`):

- **passiv ochiliş**: tinglanayotgan portga SYN kelsa — SYN-ACK (holat `SynRcvd`), yakuniy
  ACK dan keyin ulaniş tinglovçi **navbatiga** tuşadi (backlog 16, töla bölsa SYN taşlanadi
  va mijoz qayta uriniadi); SYN-ACK yöqolsa — RTO bilan qayta jönatiladi;
- tinglanmayotgan portga SYN — darhol **RST** (mijoz "ulaniş rad etildi" ni oladi);
- kiruvçi maʼlumotda **tartib raqami tekşiruvi**: takroriy yoki tartibsiz segment taşlanib,
  joriy ACK qayta yuboriladi; qabul buferi (256 KB) töla bölsa segment qabul qilinmaydi;
- **oqim nazorati**: yöldagi tasdiqlanmagan baytlar 48 KB dan oşmaydi — katta fayl
  jönatilayotganda dastur tasdiq kelişini kutadi; yopişda jönatilgan maʼlumot tasdiqlanişi
  (2 s gaça) kutiladi, peer FIN yuborgan bölsa javob FIN ham jönatiladi;
- tizim çaqiruvlari: `SYS_TCP_LISTEN` (50), `SYS_TCP_ACCEPT` (51, kutiş vaqti va peer
  manzili bilan; vaqt tugasa `ERR_TIMEOUT`), `SYS_TCP_UNLISTEN` (52). **1024 dan kiçik
  portlar** (masalan, 80) faqat tizim dasturi yoki administratorga; qafasdagi (`qafas`)
  jarayon tinglay olmaydi. Dastur tugaganda uning tinglovçilari avtomatik yopiladi.
- foydalanuvçi kutubxonasi: `zamin::net::Listener::bind(port)` → `accept(ms)` →
  `(Tcp, ip, port)`.

**`veb [port] [papka]`** — statik HTTP/1.1 fayl serveri (standart: 8080, joriy papka):
`GET` va `HEAD`, `index.html`, MIME turlari (html, css, js, json, png, jpg, svg, wasm, …),
papka röyxati (HTML, saralangan, `../` havolasi), `/papka` → **301** `/papka/`, **404**,
**405** (`Allow: GET, HEAD`), `%XX` dekodlaş (UTF-8 nomlar: `/b%C3%B6%C5%9F/` → `/böş/`),
`..` va boşqaruv belgilari — **403** (papkadan taşqariga çiqib bölmaydi). Har sörov
terminalda jurnalga yoziladi. Har ulaniş **alohida oqimda** (bir vaqtda 8 tagaça) — sekin
yoki jim mijoz boşqalarni kutdirmaydi; **HTTP/1.1 keep-alive**: bitta ulanişda ketma-ket
sörovlar (5 s böş turiş, 100 sörovgaça; HTTP/1.0 — faqat `Connection: keep-alive` bilan),
mijoz ulanişni yopsa oqim darhol böşaydi.

```
abbosjon@zamin:~> veb 8080 /tmp/sayt &
  [12 veb fonda]
veb: http://10.0.2.15:8080/ → /tmp/sayt (töxtatiş: Ctrl+C)
[   41s] 10.0.2.2:40512 GET / 200
[   41s] 10.0.2.2:40514 GET /rasm.png 200
[   42s] 10.0.2.2:40516 GET /../tizim/versiya 403
```

QEMU da xostdan oçiş: `-nic user,hostfwd=tcp:127.0.0.1:8080-:8080`, keyin brauzerda
`http://127.0.0.1:8080/`. Sinov: `scripts/agent/seriya_veb.py` (verify.sh full içida) —
xostdan 15 tekşiruv: index.html, MIME, 301/403/404/405, `HEAD`, papka röyxati, ~120 KB
fayl (terminal dasturi) **bayt-bayt** soliştiriladi, 40 ta ketma-ket sörov, bitta ulanişda
5 ta keep-alive sörov, 6 ta jim ulaniş fonida 10 ta sörov (3 s dan tez); `veb --sinov` —
manzil tozalaş, MIME, keep-alive qoidasi va sarlavha tahlilining içki sinovi.

### Loopback: OS içida mijoz va server (`127.0.0.1`, `localhost`)

Özimizga jönatilgan IPv4 paketlar (127.0.0.0/8 va interfeysning öz IP si) tarmoq kartasiga
çiqmaydi: ular **loopback navbatiga** tuşadi va tarmoq oqimi ularni kelgan paket kabi qayta
işlaydi (TCP, UDP, ICMP). ARP kerak emas; 127.x ga jönatilganda manba ham 127.0.0.1;
tarmoqdan kelgan 127.x manzilli paketlar soxta deb taşlanadi; tarmoq kartasi bölmasa ham
loopback işlaydi. `localhost` → 127.0.0.1.

```
test@zamin:~> veb 8080 /tmp/w &
test@zamin:~> yukla 127.0.0.1:8080 /ichki/a.txt
matn fayli
test@zamin:~> yukla http://localhost:8080/ichki/a.txt     # URL, port bilan
test@zamin:~> yukla 127.0.0.1:9 /                         # yopiq port — darhol RST
  ulanib bölmadi
test@zamin:~> ping 127.0.0.1
```

Brauzer ham öz serverimizni oçadi: `xizmat qosh sayt veb 8080 /dasturlar` → brauzerda
`http://127.0.0.1:8080/`:

![Brauzer: loopback orqali mahalliy veb xizmati](docs/web-mahalliy.png)

Sinov: `seriya_veb.py` (yukla 127.0.0.1 / localhost / öz IP, papka röyxati, yopiq port, ping)
va `verify.sh mahalliy` (GUI: xizmat → terminal yopiladi → brauzer → papka röyxati havolalari
piksel böyiça tekşiriladi, surat `docs/web-mahalliy.png`).

### Xizmatlar: yuklanişda avtomatik işga tuşadigan dasturlar (`xizmat`)

Masalan, veb-sayt VPS qayta yuklangandan keyin ham, heç kim kirmasdan işlab tursin:

```
abbosjon@zamin:~> xizmat qöş sayt veb 80 /dasturlar
  sayt: qöşildi va işga tuşirilmoqda
abbosjon@zamin:~> xizmat
  NOM          HOLAT           PID  QAYTA  EGASI      BUYRUQ
  sayt         işlayapti        33      0  abbosjon   veb 80 /dasturlar
abbosjon@zamin:~> xizmat jurnal sayt
veb: http://10.0.2.15:80/ → /dasturlar (töxtatiş: Ctrl+C)
[   52s] 10.0.2.2:41234 GET /salom 200
abbosjon@zamin:~> xizmat töxtat sayt        # boşla | qayta | öçir
```

- Röyxat diskdagi sozlamalarda saqlanadi (`xizmat=nom uid dastur argumentlar`); yuklaniş
  oxirida yadro oqimi **"xizmatlar"** (`src/xizmat.rs`) yoqilgan xizmatlarni **kirişsiz**
  işga tuşiradi va har 500 ms da kuzatadi. Jurnalda: `[xizm] sayt: işga tuşdi (PID 33)`.
- Kutilmaganda tugagan xizmat **qayta tuşiriladi**; 60 soniyada 5 marta tugasa — `xato`
  holati (cheksiz aylanmaydi), `xizmat boşla` bilan qölda tiklanadi.
- Xizmat uni qöşgan administrator nomidan (uid) işlaydi: stdin — böş, stdout/stderr — quvur
  orqali xizmat jurnaliga (xotirada oxirgi 8 KB, `xizmat jurnal NOM`); `XIZMAT=nom` muhit
  özgaruvçisi. 1024 dan kiçik port (80) administrator xizmatiga ruxsat etiladi.
- Tizim çaqiruvi `SYS_SERVICE` (53): röyxat va jurnal — hammaga; qöşiş, öçiriş, boşlaş,
  töxtatiş, qayta tuşiriş — faqat administratorga; qafasdagi jarayonga — taqiqlangan.
- Sinov (`seriya_veb.py`): qöşiş, takroriy nom / yöq dastur xatolari, HTTP orqali fayl
  (bayt-bayt), röyxat, jurnal, töxtatilgan xizmat javob bermasligi, qayta boşlaş, qisqa
  yaşaydigan dastur (`salom`) 5 marta tuşirilib `xato` ga ötişi, **qayta yuklanişdan keyin
  kirişsiz** HTTP javob; yadro self-test `[ok] xizmatlar` (sozlama qatori tahlili).

Çeklovlar: tashqi manzilga ICMP ni QEMU SLIRP ötkazmaydi (TCP/UDP ötadi); TCP oddiy
(qayta jönatişli, lekin tiqilinç nazorati va tanlab tasdiqlaş yöq); `veb` bir vaqtda 8 tadan
köp ulanişga xizmat qilmaydi (qolganlari navbatda kutadi).

## Boşqa fayl tizimlari (FAT)

Ikkinçi disk FAT16/FAT32 formatida bölsa, u yuklanişda `/fat` papkasiga (faqat öqiş) ulanadi:

```
abbosjon@zamin:~> fayllar /fat
  -r--r--r-- tizim   45 B  readme.txt   ...
abbosjon@zamin:~> öqi /fat/readme.txt
```

Qisqa (8.3) nomlar; yoziş ham qöllanadi (yaratiş/qayta yoziş).

## Fayllar va rasmlar

Grafik **Fayllar menejeri** papkalar içida yuradi va fayllarni turiga qarab
tanib, mos ilovada oçadi:

- fayl turi kengaytmadan aniqlanadi (papka, rasm, matn, dastur, audio, video,
  arxiv) va tur ikonasi bilan körsatiladi;
- rasm faylini bossangiz — **rasm köruvçi** uni dekodlab körsatadi;
- matn faylini bossangiz — muharrirda oçiladi (tahrirlab saqlash mumkin);
- dastur (ELF) bossangiz — maʼlumot körsatiladi.

**Rasm dekoderlari — hammasi noldan yozilgan** (ochiq kutubxonasiz):

- Raster: PNG/APNG (zlib/inflate + 5 filtr), JPEG (baseline — Huffman, IDCT,
  YCbCr), GIF (LZW), BMP/DIB, TGA, PCX, ICO/CUR, QOI, PNM (P1-P6).
- Vektor/hujjat: **SVG** (XML + path tili + Bezier/yoy), **PDF** (tuzilma +
  mazmun oqimi + FlateDecode), **EPS/AI/PS** (kiçik PostScript interpretatori),
  **DXF** (CAD), **WMF/EMF** (Windows metafayl), **CDR** (joylangan önköriniş).
  Umumiy vektor poydevori: tez skanlin rasterizator (AA toʻldiriş + chiziq).

`image::decode_file(nom, baytlar)` formatni aniqlaydi. Juda murakkab formatlar
— HEIC/AVIF, JXL, RAW (CR2/NEF…), PSD, JPEG2000 — tur böyiça tanilади (ikona),
ammo hali oçilmaydi. Vektor/hujjat formatlarida matn/font va gradient
soddalaştirilgan.

## Audio va video

**Audio dekoderlar — hammasi noldan yozilgan:**

- **WAV** (RIFF): PCM 8/16/24/32-bit, float, hamda o'yin/media kodeklari —
  G.711 **μ-law**/**A-law**, **IMA/DVI ADPCM**, **Microsoft ADPCM**.
- **AIFF/AIFC** (big-endian, 80-bit kengaytirilgan chastota).
- **FLAC** — yoʻqotishsiz (Rice, fixed/LPC, kanal dekorrelyatsiyasi).
- **MP3** (MPEG-1 Audio Layer III) — to'liq zanjir: sarlavha, yon maʼlumot,
  bit rezervuar, Huffman (ISO jadvallari), qayta kvantlaş, qayta tartiblaş,
  stereo (MS/intensity), antialias, IMDCT (uzun/qisqa bloklar), polifaz sintez
  filtri. Taniş barcha versiyalar uçun (MPEG-1/2/2.5, Layer I/II/III, VBR, ID3).
  ffmpeg bilan tekşirilgan (korrelyatsiya 1.0000).
- **OGG/Vorbis** — to'liq dekod (noldan): OGG konteyner, Vorbis kodkitoblari
  (Huffman + VQ qidiruv), floor1 egri chizigʼi, residue (0/1/2 turlari), kanal
  birikuvi (coupling), teskari MDCT va oyna/overlap-add. Metama'lumot va teglar
  (vendor, TITLE/ARTIST…) ham. ffmpeg bilan tekşirilgan (korrelyatsiya 1.0000).

Grafik **Övoz köruvçi** toʻlqin shaklini chizadi va virtio-sound orqali chaladi.

**Video:**

- **MJPEG/AVI** — to'liq dekod qilinadi (kadrlar JPEG dekoderi orqali), GUI da
  ketma-ket oʻynatiladi. ffmpeg bilan kadr-ba-kadr tekşirilgan.
- **MP4/MOV** (ISO BMFF), **MKV/WebM** (EBML) — konteyner, kodek, oʻlçam va
  davomiylik taniladi (H.264/HEVC/VP9/AV1 kodeklari hozircha dekod qilinmaydi).

`audio::decode(nom, baytlar)` va `video::decode_frames(baytlar)` dekodlaydi.
Namuna fayllar: `Musiqa/zamin.wav`, `Musiqa/zamin.mp3`, `Videolar/zamin.avi`.

## Foydalanuvçilar va ruxsatlar

- `hisoblar` — röyxat; administrator `hisoblar qöş dilnoza` / `hisoblar öçir dilnoza`.
  Har bir foydalanuvçi öz paroli bilan kiradi (disk kaliti har biriga alohida öralgan).
- Fayl ruxsatlari (`rwx`, egasi/boşqalar): uy papkalari maxfiy (700), `/vaqtinçalik` — umumiy
  (har kim faqat öz faylini öçiradi). `ruxsat 600 fayl` — özgartiriş; `fayllar` ruxsat, egasi va
  vaqtni körsatadi. Dasturni işga tuşiriş uçun "x" ruxsati kerak.
- Har bir jarayonning egasi bor; faqat öz jarayonlaringizni töxtata olasiz (administrator — hammasini).
- `çeklangan dastur` — qafas: dastur faqat joriy papka içida işlaydi, boşqa dastur işga tuşira
  olmaydi, nomli kanallarni oça olmaydi (`çeklangan qafas` — tekşiruv).
- Kanallar: boşqa foydalanuvçining kanalini nom orqali oçib bölmaydi (`ommaviy/...` bundan mustasno);
  nomsiz kanallar faqat dastak orqali beriladi.
- `mintaqa +5` — vaqt mintaqasi (administrator); `vaqt` — sana va vaqt.

## Işonçlilik

- **Yadro jurnali** — yadro çiqargan barça xabarlar xotiradagi halqa buferda saqlanadi;
  `jurnal [qatorlar]` ularni körsatadi.
- **Panic diskka yoziladi** — yadro xatosi (panic) yuz bersa, xabar (qaysi yadro, vaqt, sabab)
  qulfsiz va uzilişsiz diskka yoziladi; keyingi yuklanişda `[xavf] oldingi işga tuşirişda...`
  körinadi. Şunda sabab elektr öçsa ham yöqolmaydi.
- **Fuzz sinovi** — `fuzz` dasturi tizim çaqiruvlariga minglab tasodifiy argumentlar yuboradi
  (yadro manzillari, xaritalanmagan manzillar, ulkan sonlar...). Yadro heç qaçon qulamasligi va
  har bir foydalanuvçi manzilini tekşirişi kerak. Yuklanişda 15000 ta çaqiruv bilan avtomatik
  sinaladi; `fuzz [son]` bilan qölda ham işga tuşiriş mumkin.

Fuzz sinovi tufayli uçta haqiqiy xato topildi va tuzatildi: `SYS_SLEEP` va `SYS_MAP` da
son töliş (overflow), hamda kanallar dastak yopilganda böşatilmay, jadvalni töldirişi.

## Tillar

Asosiy til — **özbekça**, 2026-yilgi yangi lotin alifbosida (Ş, Ç, Ö, Ğ va tutuq belgisi ʼ).
Qöşimça tillar: **русский** va **English**.

- Terminalda tilni almaştiriş: `til ru`, `til en`, `til uz` (yoki `язык ru`, `lang en`)
- Yuklaşda tanlaş: `cargo run -- -append til=ru`
- Buyruqlarni istalgan tilda yoziş mumkin: `yordam`, `помощь`, `help`

Kod içidagi barça izohlar va hujjatlar ham yangi alifboda yoziladi.

## Zamin terminali

Terminal — oddiy foydalanuvçi dasturi (`/dasturlar/terminal`). Yadro uni kirişdan keyin
"işonçli" jarayon sifatida işga tuşiradi: faqat u tizim buyruqlarini (parol, tiklaş, öçir...)
yadroga uzata oladi; u işga tuşirgan dasturlarga bu huquq ötmaydi.

```
abbosjon@zamin:~> ekran mevalar.txt | izla an | sana     # quvurlar
abbosjon@zamin:~> tartib -t mevalar.txt > tartib.txt     # çiqişni faylga
abbosjon@zamin:~> aks yana bir qator >> mevalar.txt       # faylga qöşiş
abbosjon@zamin:~> kir Hujjatlar                           # joriy papka
abbosjon@zamin:~/Hujjatlar> hisobla 50000000              # Ctrl+C — töxtatiş
abbosjon@zamin:~> soat &                                   # fonda
abbosjon@zamin:~> muhit SALOM=dunyo                        # muhit özgaruvçisi
abbosjon@zamin:~> örnat /dasturlar/salom meningsalom       # ~/dasturlar ga örnatiş
abbosjon@zamin:~> çiqiş                                    # çiqiş (qayta kiriş)
```

- har bir jarayonda standart kiriş/çiqiş/xato (0, 1, 2): konsol, quvur yoki fayl;
- quvurlar: öquvçi maʼlumot kelgunça uxlaydi, yozuvçilar yopilsa — "fayl oxiri";
- joriy papka va muhit özgaruvçilari (`PATH`, `UY`, `FOYDALANUVCHI`) bolaga meros bölib ötadi;
- Ctrl+C — oldingi plandagi dasturni töxtatadi, Ctrl+D — kiriş oxiri;
- grafik terminal oynasida ham Ctrl kuzatiladi (çap 29 / öng 97): `Ctrl+C` — oldingi planda
  dastur bölsa u töxtatiladi va `^C` çiqadi, bölmasa terilgan qator `^C` bilan
  bekor qilinib yangi taklif çiqadi; `Ctrl+L` — ekran tozalanadi (scrollback saqlanadi,
  yuqoriga aylantirib körish mumkin); `Ctrl+U` — kiriş qatori öçiriladi; `Ctrl+D` — böş
  qatorda terminal oynasi yopiladi. Boşqa oynalarda (masalan, muharrirda) Ctrl+harf belgi
  sifatida kiritilmaydi, Alt yorliqlari özgarmagan. Mantiq sof funksiyada:
  `gui::term_ctrl_action(tugma, fg_pid, qator_böşmi) -> TermCtrl`; yuklanişda
  `[ok] terminal Ctrl` 4 yorliq va oldingi plan bor/yöq holatlarini tekşiradi.
  Grafik terminal işonçsiz jarayon bölgani uçun global `FOREGROUND` ni özgartira olmaydi —
  endi u `zamin::set_foreground(pid)` bilan jarayonning öz `fg` maydonini belgilaydi (yadro
  faqat 0 yoki terminalning bevosita bolasini qabul qiladi), GUI esa
  `task::foreground_of(terminal_pid)` orqali faqat şu oynaning dasturini töxtatadi.

![Terminal: ping dan keyin Ctrl+C](docs/apps/terminal-ctrlc.png)
- fondagi dastur klaviaturani "öğirlamaydi" (uning kirişi böş);
- töxtatiş xavfsiz: jarayon yadro içida (masalan, qulf uşlab turganda) uzilmaydi, foydalanuvçi
  rejimiga qaytayotganda özi tugaydi.

### Fayl buyruqlari: nusxa, köçir, qidir, bosh, oxir, hajm

```
test@zamin:~> nusxa /tmp/a.txt /tmp/b.txt          # cp / копировать
  nusxalandi: /tmp/a.txt → /tmp/b.txt (52 B)
test@zamin:~> qidir -n zamin /tmp/b.txt             # grep / искать  [-i] [-n] naqsh fayl
1:Salom zamin OS
test@zamin:~> bosh -n 1 /tmp/b.txt                  # head / начало  [-n N | -N] fayl
test@zamin:~> oxir -n 1 /tmp/b.txt                  # tail / конец   [-n N | -N] fayl
test@zamin:~> hajm /tmp/b.txt                       # wc / счёт
  3 qator, 8 söz, 52 bayt  /tmp/b.txt
test@zamin:~> köçir /tmp/b.txt /tmp/c.txt           # mv / переместить (aliaslar: kochir, kocir)
  köçirildi: /tmp/b.txt → /tmp/c.txt
```

- Buyruqlar uç tilda (uz/ru/en nomlari) va ASCII aliaslar bilan (`kochir`, `nusxala`, `счет`)
  ham grafik terminalda (`/dasturlar/terminal`), ham yadroning seriya zaxira qobiğida
  (`src/shell.rs`) bor; Tab bilan töldiriş ularni ham taniydi. `bosh`/`oxir` standart — 10 qator.
- Manzil papka bölsa (`nusxa a.txt ~`) — fayl nomi saqlanib, şu papkaga yoziladi.
- `nusxa` — `open/read/write` syscall'lari orqali; `köçir` — yangi `SYS_RENAME` (49) tizim
  çaqiruvi: maʼlumot nusxalanmaydi, tugun yangi papkaga ulanadi, manba yöqoladi. Ruxsatlarni
  yadro tekşiradi (öqiş, ikkala papkaga yoziş, sticky `/tmp`, tizim fayllari) — masalan
  `nusxa a.txt /tizim/x` → `ruxsat yöq`. Xatolar va foydalaniş matni joriy tilda çiqadi.
- Mantiq bitta umumiy faylda — `src/matn.rs` (`parse_grep`, `grep`, `parse_count`, `head`,
  `tail`, `wc`, `dest_path`); yadro uni `mod matn`, foydalanuvçi kutubxonasi `zamin::matn`
  (`include!`) sifatida oladi. Yuklanişda `[ok] matn buyruqlari` va `terminal --self-test`
  tekşiradi; `verify.sh full` dagi seriya qobiq sinovi (`scripts/agent/seriya_qobiq.py`)
  toza diskda sozlaşdan ötib, `yoz` → `nusxa` → `qidir -n` → `bosh/oxir -n 1` → `hajm` →
  `köçir` (manba yöqolişi) va ruxsat xatolarini kutilgan natija bilan soliştiradi.

![Terminal: fayl buyruqlari](docs/terminal-buyruqlar.png)

### Buyruqlar zanjiri (`;`, `&&`, `||`), `$?` va glob (`*`, `?`)

```
test@zamin:~> kir /tmp/g; joy                       # ; — ketma-ket
  /tmp/g
test@zamin:/tmp/g> fayllar *.txt && aks tayyor      # && — oldingisi muvaffaqiyatli bölsa
  -rw-r--r-- test              4 B  2026-12-03 04:15  a.txt
  -rw-r--r-- test              5 B  2026-12-03 04:15  b.txt
tayyor
test@zamin:/tmp/g> yolğon && aks yöq || aks ok      # || — oldingisi xato bilan tugasa
ok
test@zamin:/tmp/g> öqi yöq.txt; aks kod $?          # $? — oxirgi çiqiş kodi
  /tmp/g/yöq.txt: topilmadi (-3)
kod 1
test@zamin:/tmp/g> aks 'a;b' "*.txt" *.png *.yöq    # qöştirnoq içida — aynan; mos kelmasa — özgarmaydi
'a;b' "*.txt" rasm.png *.yöq
```

- Qator qöştirnoqlarni (`'…'`, `"…"`) hisobga olib `;`, `&&`, `||` böyiça bölinadi; yakka `|`
  (quvur) va `&` (fon) bölak içida qoladi. Zanjir bash kabi çapdan öngga: `a && b || c` da `a`
  xato bölsa `b` taşlab ötiladi, `c` işlaydi.
- Çiqiş kodlari: dastur — `çiqiş(kod)` qiymati; nomaʼlum buyruq — 127; içki buyruqlar — xato
  xabari çiqarsa 1, aks holda 0; `rost`/`true` — 0, `yolğon`/`false` (alias `yolgon`) — 1.
  `$?` bittalik qöştirnoq içida almaştirilmaydi. `çiqiş N` terminalni N kodi bilan yopadi.
- Glob: argumentlardagi `*` (istalgan, böş ham) va `?` (bitta belgi, ö/ş ham) joriy yoki
  körsatilgan papka (`Hujjatlar/*.txt`) fayllari bilan almaştiriladi, natija saralangan.
  Nuqtali (yaşirin) fayllar faqat naqsh ham nuqtadan boşlansa (`.*`) mos keladi. Buyruq nomi
  (birinçi söz, `|` dan keyingisi) va qöştirnoq içidagi belgilar kengaytirilmaydi, mos kelmasa
  söz özgarmaydi (`hisobla 2*3` ham buzilmaydi). `fayllar` va `öqi` endi bir neçta yöl oladi.
- Mantiq sof funksiyalarda (`user/src/bin/terminal.rs`): `split_chain`, `should_run`,
  `expand_status`, `glob_match`, `expand_globs`, `run_chain`; `terminal --self-test` 15 ta
  `glob_match` (`*.txt`, `a?c`, `*` böş nomda, nuqtali fayllar...), 8 ta `expand_globs` va
  zanjir holatlarini (`yolğon && x || aks ok` → ok, `a; b`, qöştirnoq içidagi `;`, `$?`,
  `çiqiş` zanjirni töxtatişi) tekşiradi. `verify.sh full` dagi seriya qobiq sinovi toza
  diskda `fayllar *.txt && aks tayyor`, `öqi ?.txt`, `||`, `$?` (1, 0, 127) ni tekşiradi.

### Özgaruvçilar (`$NOM`, `${NOM}`) va tarixni kengaytiriş (`!!`, `!N`, `!söz`)

```
test@zamin:~> muhit X=salom
test@zamin:~> aks $X-${X}! '$X' $UY
salom-salom! '$X' /uy/test
test@zamin:~> aks bir
bir
test@zamin:~> !!
aks bir
bir
test@zamin:~> tarix 3
    33  aks $X-${X}! '$X' $UY
    34  aks bir
    35  tarix 3
test@zamin:~> !muhit
muhit X=salom
test@zamin:~> !yöq
  !yöq: tarixda topilmadi
```

- `$NOM` va `${NOM}` — muhit özgaruvçisi (`muhit NOM=qiymat` bilan qöyiladi; `PATH`, `UY`,
  `FOYDALANUVCHI` …); yöq özgaruvçi böş satrga aylanadi. Bittalik qöştirnoq içida, yakka `$`,
  `$1`, `$-` va yopilmagan `${` özgarmaydi. `$?` bilan birga zanjirning har bölagida qayta
  hisoblanadi (`muhit X=1; aks $X` işlaydi).
- `!!` — oxirgi buyruq, `!N` — `tarix` dagi N-raqamli buyruq, `!söz` — şu söz bilan
  boşlanadigan oxirgi buyruq. Kengaytirilgan qator avval körsatiladi va tarixga şu holda
  yoziladi; topilmasa — xato va `$?` = 1. `!=`, `! ` va qöştirnoq (`'a!!b'`) içi tegilmaydi.
- `tarix [N]` (`history`) — raqamlangan tarix (oxirgi N ta).
- Sof funksiyalar `expand_vars` va `expand_history`; `terminal --self-test` 8 + 7 holatni,
  seriya qobiq sinovi esa toza diskda `$X`, `${X}`, `!!`, `!N`, `!söz`, `tarix 2` ni tekşiradi.

### Buyruqlar tarixi va Tab bilan töldiriş

- **↑ / ↓** — oldingi / keyingi buyruq; oxirida terilayotgan qator (qoralama) qaytadi.
  Oxirgi 100 buyruq `~/.zamin/terminal_tarix` ga saqlanadi va keyingi oçilişda yuklanadi;
  böş va ketma-ket takroriy qatorlar qöşilmaydi.
- **Tab** — birinçi sözda (va `|` dan keyin) içki buyruqlar (uz/ru/en nomlari) va `PATH`
  dagi dasturlar, keyingi sözlarda joriy papkadagi fayl/papka nomlari (papkaga `/` qöşiladi,
  `Hujjatlar/x` kabi yöllar ham). Bir neçta moslik bölsa umumiy prefiks töldiriladi,
  ikkinçi Tab variantlarni röyxat qilib çiqaradi.
- Grafik oyna terilgan matnni boşqaruv baytlari bilan (`ESC[A`, `ESC[B`, `\t`, `0x7f`)
  quvurga yuboradi; terminal qatorni `\r` + taklif + matn + `ESC[K` bilan qayta çizadi.
- Mantiq sof funksiyalarda (`History::push/prev/next`, `complete`, `tab_line`) —
  yuklanişda `terminal --self-test` ularni tekşiradi: `[ok] terminal tarix/tab`.

![Terminal: Tab bilan töldiriş](docs/apps/terminal-tab.png)

### Aylantiriş tarixi (scrollback) va qatorlarni öraş

- Grafik terminal oxirgi **2000 qator**ni saqlaydi (eskilari har baytda emas, bitta
  `drain` bilan kesiladi) — ekrandan çiqqan çiqiş yöqolmaydi.
- **Siçqon ğildiragi** yoki **Shift+PageUp / Shift+PageDown** — tarixni aylantiriş;
  yangi çiqiş kelganda yoki boşqa tugma bosilganda terminal pastga qaytadi.
  Öng çetda ingiçka aylantiriş çiziği körinadi.
- Oyna enidan uzun qatorlar keyingi vizual qatorga **söz böyiça** (böşliq bölmasa —
  belgi böyiça) öraladi, kesilib ketmaydi; oyna ölçami özgarganda qayta hisoblanadi.
- Sof funksiyalar `termbuf::wrap_lines(lines, cols)` → `(qator, boşlanış, tugaş)` va
  `termbuf::trim` — yuklanişda tekşiriladi: `[ok] terminal scrollback` (3000 → 2000 qator,
  250 belgi / 80 ustun = 4 vizual qator, UTF-8 özbek/rus harflari örtasidan kesilmaydi).

![Terminal: yuqoriga aylantirilgan tarix](docs/apps/terminal-scroll.png)

### Siçqon bilan matn tanlaş, nusxa olish va joylaş

- **Sudrab tanlaş** — terminal matni ustida siçqonni bosib sudrang; tanlov kök fon bilan
  belgilanadi. Matn sohasining yuqori/pastki çetidan taşqariga sudralsa tarix aylanadi —
  tanlov scrollback içida ham işlaydi.
- **Ikki marta bosiş** — sözni tanlaydi (harf, raqam va `_ - . / ~ ʼ`: masalan, fayl yöli
  bitta söz).
- **Alt+C** (yoki öng tugma menyusi → *Nusxa olish*) tanlovni tizim almaşuv buferiga oladi.
  Oyna eniga qarab öralgan qatorlar nusxada **bitta qator** bölib qoladi.
- **Alt+V** (yoki menyu → *Joylaş*) bufer matnini xuddi terilgandek yuboradi:
  `\n` (va `\r\n`) `\r` ga — yaʼni Enter ga aylanadi, köp qatorli matn buyruqlar ketma-ketligi
  bölib bajariladi.
- Yangi çiqiş kelsa yoki tugma bosilsa, tanlov tozalanadi.
- Sof funksiyalar `termbuf::vis_to_src` (vizual qator/ustun → manba qator va bayt ofseti),
  `range_text`, `row_span`, `word_at` — yuklanişda tekşiriladi: 80 ustunda öralgan
  250 belgilik qatorda (vizual 1:10)–(3:5) tanlov aniq manba matnini qaytaradi va UTF-8
  belgi örtasidan kesilmaydi; söz çegaralari ham sinaladi.

![Terminal: öralgan qatorda tanlov va kontekst menyusi](docs/apps/terminal-select.png)

### Ranglar (ANSI SGR)

- Grafik terminal ANSI **SGR** ketma-ketliklarini tuşunadi: `0` (tiklaş), `1` / `22` (qalin),
  `30–37` / `90–97` (oddiy / yorqin matn rangi), `40–47` / `100–107` (fon), `39` / `49`
  (standart rang). `38;5;n` va `38;2;r;g;b` parametrlari taşlab ketiladi; boşqa CSI
  (kursor, `?25l`, `\x1b[K`) va OSC (`\x1b]0;…\x07`) — eʼtiborsiz, ekranga çiqmaydi.
- Har bir qator matni yonida atribut bölaklari (`termbuf::Runs` — bayt ofseti → rang/fon/qalin)
  saqlanadi: scrollback kesilişi (`trim_attrs`) va qatorni öraş ranglarni buzmaydi.
  Ikki öqişga bölingan ketma-ketlik (`\x1b[3` + `4m`) keyingi öqişda davom etadi.
- Tanlaş va nusxa olish faqat matnni oladi (ranglarsiz).
- `fayllar` / `ls` — papkalar **kök qalin**, bajariladigan fayllar yaşil; xato xabarlari
  qizil. `rang` (`colors`) — 16 rangli jadval (matn, yorqin, qalin, fon).
  Ranglar faqat grafik terminalda (`TERM=zamin-rang`); seriya konsolda oddiy matn qoladi.
- Yuklanişda `[ok] SGR: …` (`\x1b[1;31m`, `\x1b[0m`, `\x1b[92m`, bölingan `\x1b[3`+`4m`,
  nomaʼlum CSI, tarix kesilişi); `verify.sh full` terminalda `ls /`, `rang` va xato çiqişini
  suratga olib, oyna içidagi rangli piksellarni sanaydi (`shot.py` `PIXCHECK`).

![Terminal: rangli ls, rang jadvali va xato](docs/terminal-rang.png)

## Oqimlar

Bitta jarayon içida bir neçta oqim parallel (turli yadrolarda) işlaydi. Ular jarayonning
manzil maydoni, dastaklari, muhiti va joriy papkasini böliştadi.

```rust
let h = zamin::thread::spawn(|| hisobla(0, 1_000_000));
let natija = h.join();

static HISOB: zamin::sync::Mutex<u64> = zamin::sync::Mutex::new(0);
*HISOB.lock() += 1; // band bölsa — oqim uxlaydi (futex)
```

- `SYS_THREAD_CREATE / EXIT / JOIN`, `SYS_FUTEX_WAIT / WAKE`;
- istalgan oqim `exit` qilsa — butun jarayon tugaydi (qolgan oqimlar xavfsiz nuqtada töxtaydi);
- jarayon resurslari faqat barça oqimlari tugagaç böşatiladi;
- `oqimlar 4` — 4 oqimda tub sonlarni sanaydi va tezlaşişni körsatadi (~3.6x).

Yordamçi dasturlar: `ekran` (fayl/kirişni çiqariş), `izla` (qidiriş), `sana` (sanaş), `tartib` (tartiblaş).

## Dasturlar va jarayonlar

Terminalda:

```
zamin> dasturlar            # mavjud dasturlar röyxati
zamin> işlat salom          # dasturni işga tuşiriş (tugagunça kutadi)
zamin> işlat soat &         # fonda işga tuşiriş
zamin> jarayonlar           # işlayotgan jarayonlar
zamin> tugat 6              # jarayonni tugatiş
zamin> işlat hisobla 1000000 # argument bilan
zamin> işlat mijoz 7 * 6    # mijoz kalkulyator serverini işga tuşirib, kanal orqali söröv yuboradi
zamin> kanallar             # Zamin kanallari
```

Fayllar (hozirça xotirada saqlanadi):

```
zamin> fayllar uy           # papka tarkibi
zamin> yoz uy/a.txt Salom   # faylga yoziş
zamin> öqi uy/a.txt         # faylni öqiş (yoki: oqi)
zamin> papka uy/rasmlar     # papka yaratiş
zamin> taşla uy/a.txt       # öçiriş (yoki: tashla)
```

`/dasturlar` va `/tizim` — tizim papkalari: ularni özgartirib bölmaydi.

Har bir dastur EL0 (foydalanuvçi) rejimida, öz manzil maydonida işlaydi. U yadro
xotirasiga kira olmaydi — urinsa, faqat şu dastur tugatiladi (`işlat buzuq`).

Yangi dastur yoziş: `user/src/bin/` ga fayl qöşing:

```rust
#![no_std]
#![no_main]
use zamin::{fs, format, println, tr};
zamin::entry!(main);

fn main() -> i64 {
    println!("{}", tr(["Salom!", "Привет!", "Hello!"]));
    let ism = zamin::args();                       // işlat dasturim Abbos
    let _ = fs::write("/uy/ism.txt", format!("{}\n", ism).as_bytes());
    0 // çiqiş kodi
}
```

`cargo run` uni avtomatik yiğadi va yadroga joylaydi.

## Tuzilma

```
linker.ld            Xotira xaritasi (yadro 0x4020_0000 da, oldidagi 2 MiB — DTB uçun)
src/arch/boot.s      Boot: coreʼlarni ajratiş, EL2->EL1, stek, .bss
src/arch/vectors.s   Istisnolar vektor jadvali (16 ta kiriş)
src/arch/switch.s    Kontekst almaştiriş, yadro oqimi boşlaniş nuqtasi
src/main.rs          kernel_main, panic handler
src/uart.rs          PL011 UART drayveri, print!/println!
src/exceptions.rs    Istisnolarni qayta işlaş (ESR/ELR/FAR)
src/power.rs         PSCI: öçiriş / qayta yuklaş, quvvat tugmasidan muloyim öçiriş
src/drivers/pwrbtn.rs Quvvat tugmasi: ACPI GED (ACPI0013) va PL061 gpio-keys
src/sync.rs          SpinLock
src/dtb.rs           Device Tree öquvçisi (RAM, UART, GIC, PCIe, til, PSCI usuli)
src/memory/frame.rs  Fizik sahifa allokatori (bitmap)
src/memory/mmu.rs    MMU, sahifa jadvallari, map/unmap/translate
src/memory/heap.rs   Kernel heap (free list) — Box/Vec/String işlaydi
src/gic.rs           GICv2/GICv3 uzilişlar boşqaruvçisi (versiya DTB dan)
src/efi.rs           UEFI kiriş nuqtasi: DTB/ACPI, xotira xaritasi, ExitBootServices
src/acpi.rs          ACPI öquvçisi: RSDP/XSDT, MADT, GTDT, SPCR, MCFG, FADT, DSDT (GED)
src/drivers/pci.rs   PCIe ECAM: sanaş, BAR lar, virtio-pci qurilmalari
src/timer.rs         ARM taymeri (100 Hz)
src/irq.rs           Uzilişlarni drayverlarga tarqatiş
src/task/mod.rs      Jarayonlar va rejalaştiruvçi (round-robin, 10 ms)
src/task/elf.rs      ELF64 yuklovçi
src/task/syscall.rs  Tizim çaqiruvlari
src/task/uaccess.rs  Foydalanuvçi xotirasi: tekşiriş + nusxalaş (PAN bilan)
src/fs/mod.rs        VFS + ramfs: /dasturlar, /tizim, /uy
src/ipc.rs           Zamin kanallari — jarayonlararo xabar almaşiş
src/abi.rs           Tizim çaqiruvlari raqamlari (yadro va dasturlar uçun umumiy)
build.rs             Foydalanuvçi dasturlarini yiğib, yadroga joylaydi
user/src/lib.rs      `zamin` kutubxonasi: tizim çaqiruvlari, println!, tr(), Channel, spawn/wait
user/src/heap.rs     Foydalanuvçi xotira ajratuvçisi (Vec, String, format! işlaydi; oqimlar uçun xavfsiz)
user/src/thread.rs   Oqimlar: spawn, join
user/src/sync.rs     Futex asosidagi Mutex
user/src/fs.rs       Fayllar: File, read, write, list, mkdir, remove
user/src/bin/        Dasturlar: terminal, tarmoq, ping, yukla, oqimlar, qafas, fuzz, ekran, izla, sana, tartib, salom, hisobla, soat, buzuq, sinov, fayl, kalkulyator, mijoz, katta
src/setup.rs         Birinçi sozlaş (til, ism, login, parol) va kiriş
src/accounts.rs      Foydalanuvçi hisoblari, parol xeşi
src/config.rs        Diskdagi sozlamalar
src/crypto/          SHA-256, HMAC, PBKDF2, ChaCha20, Poly1305, AEAD (noldan)
src/random.rs        Kriptografik tasodifiy sonlar generatori
src/fs/zaminfs.rs    ZaminFS 2 — bloklar, copy-on-write, şifrlangan daraxt
src/fs/file.rs       Fayl mazmuni: bloklar, keş, diskdan öqiş
src/security.rs      `xavfsizlik` buyruği
src/drivers/virtio.rs      virtio-mmio transporti
src/drivers/virtio_rng.rs  virtio-rng drayveri
src/drivers/virtio_blk.rs  virtio-blk disk drayveri (v1 va v2)
src/line.rs          Qator tahrirlovçisi (UTF-8, yaşirin parol kiritiş)
scripts/qemu.sh      `cargo run` uçun: disk obrazini yaratadi va QEMU ni işga tuşiradi
src/i18n.rs          Köp tillilik: özbekça (asosiy), русский, English
src/shell.rs         Kiriş, terminalni işga tuşiriş, tizim buyruqlari (SYS_ADMIN), zaxira terminal
src/pipe.rs          Quvurlar
src/time.rs          Sana/vaqt, vaqt mintaqasi
src/klog.rs          Yadro jurnali (halqa bufer)
src/drivers/virtio_net.rs  virtio-net drayveri
src/net/              Tarmoq stegi: Ethernet, ARP, IPv4, ICMP, UDP, TCP, DHCP, DNS; IPv6 (ipv6.rs: NDP, SLAAC, ICMPv6)
src/fs/fat.rs         FAT16/FAT32 öquvçi (faqat öqiş)
src/net/tls.rs        TLS 1.3 mijozi (X25519, ChaCha20-Poly1305, HKDF)
src/crypto/x25519.rs  X25519 kalit almaşinuvi
src/crypto/hkdf.rs    HKDF-SHA256 va TLS 1.3 kalit jadvali
src/drivers/virtio_gpu.rs  virtio-gpu 2D drayveri
src/gfx/mod.rs        Çiziş: piksel, töğriburçak, matn, gradient
src/gfx_font.rs       8×16 bitmap şrift
src/drivers/virtio_input.rs  Klaviatura/planşet drayveri
src/gui.rs            Oynalar menejeri (oynalar, terminal, vazifalar paneli)
src/termbuf.rs        Grafik terminal: scrollback çegarasi va qatorlarni öraş (sof funksiyalar)
user/src/bin/terminal.rs  Zamin terminali (foydalanuvçi rejimida)
```

## Yöl xaritasi

- [x] **1. Boot** — AArch64 entry, EL2→EL1, UART konsol, istisnolar vektori, PSCI
- [x] **2. Xotira** — DTB, fizik sahifa allokatori, MMU + sahifa jadvallari, kernel heap (`alloc`)
- [x] **3. Uzilişlar** — GICv2 drayveri, ARM taymeri, klaviatura uzilişi, Zamin terminali
- [x] **4. Jarayonlar** — kontekst almaştiriş, rejalaştiruvçi, EL0 foydalanuvçi rejimi, har jarayonga öz manzil maydoni, ELF yuklovçi
- [x] **5. Syscallʼlar va IPC** — 20 ta tizim çaqiruvi; "Zamin kanallari" — nomli xabar kanallari
- [x] **5½. Yadro markazi** — W^X himoya, foydalanuvçi heapʼi, dastur işga tuşiriş/kutiş, argumentlar, VFS + ramfs
- [x] **6. SMP** — barça yadrolar (PSCI CPU_ON), köp yadroli rejalaştiruvçi, yadrolararo uzilişlar (SGI)
- [x] **5. Foydalanuvçilar va ruxsatlar** — bir neçta hisob, fayl ruxsatlari, jarayon egasi, qafas, kanal huquqlari
- [x] **6. Vaqt** — RTC, vaqt mintaqasi (standart Toşkent, UTC+5), fayl vaqtlari
- [x] **7. Drayverlar** — virtio-blk disk, virtio-net tarmoq, virtio-rng; GPU/klaviatura — grafika bilan
- [x] **7½. Birinçi sozlaş** — til, hisob (login + parol), tilga mos tizim papkalari, kiriş ekrani
- [x] **8. Fayl tizimi** — VFS + ZaminFS 2 (bloklar, copy-on-write, şifrlangan daraxt)
- [x] **9. Işonçlilik** — yadro jurnali, panic diskka yoziladi, fuzz sinovi
- [x] **8½. Yadro himoyasi** — qörğonli yadro steklari, PAN, WXN, böşatilgan xotirani nollaş, ASLR
- [x] **9. Grafika** — virtio-gpu framebuffer, şrift, oynalar menejeri, grafik terminal, sichqoncha/klaviatura
- [x] **9½. Media** — rasm (16+ format), audio (WAV/AIFF/FLAC/MP3/OGG-Vorbis + ADPCM/μ-law/A-law), video (MJPEG/AVI dekod; MP4/MOV/MKV/WebM taniş) — hammasi noldan, ffmpeg bilan tekşirilgan
- [ ] **10. Foydalanuvçi muhiti** — Zamin terminali, Zamin paneli, ilovalar (davom etmoqda)
- [x] **10½. VPS porti** — UEFI yuklaniş (BOOTAA64.EFI), GICv3, virtio-pci, ACPI zaxira yöli, GPT disk obrazi va örnatiş skripti
- [ ] **11. Haqiqiy apparat** — Raspberry Pi 4/5 porti

## Grafika

Zamin OS'da to'liq grafik muhit bor (virtio-gpu, 32-bit rang) — tiniq
(anti-aliased) va har qanday ekran ölçamiga moslaşadi:

- özimiz yozgan virtio-gpu 2D drayveri (resurs, scanout, transfer, flush);
  ekranning afzal körilgan ölçamini soraydi (GET_DISPLAY_INFO) va shunga moslaşadi;
- silliq (anti-aliased) masshtablanadigan şrift: har belgi 0..255 qamrov
  xaritasi + metrikalar, chizishda 2x2 supersampling bilan istalgan ölçamga
  moslaşadi — DejaVu Sans (UI) va Sans Mono (terminal), özbek/rus/belgilar;
- gfx: alfa aralaştiriş, gradient, yumaloq burçakli shakllar, doira, soya;
- UI mac'dan ilhomlanib (ammo ko'çirmay) — yumaloq oynalar, svetofor nuqtalari,
  yuqori menyu paneli, markazlashgan dok va yumaloq ilova ikonalari;
- barça ölçamlar ekrandan kelib çiqadi: 800×600, 1024×768, 1440×900 da tiniq.

```sh
# Oynada (grafik muhit kerak):
cargo build && sh scripts/qemu-gfx.sh target/aarch64-unknown-none-softfloat/debug/kernel
# Serversiz skrinshot (PNG):
python3 scripts/screenshot.py target/aarch64-unknown-none-softfloat/debug/kernel ekran.png
```

GPU va kiriş (virtio-input) bölsa, to'liq grafik muhit işga tuşadi:

- **Grafik kiriş (login):** yuklanişda chiroyli parol ekrani — foydalanuvçi
  parolni kiritadi, toʻgʻri bölsa şifrlangan disk ulanadi va ish stoliga ötiladi.
  Bir neçta hisob bölsa — sichqoncha bilan tanlaş. (Grafika bölganda serial faqat
  maʼmur zaxira konsuli bölib qoladi.)
- **Oynalar menejeri:** sichqoncha kursori, siljitiladigan oynalar (sarlavha,
  yopiş tugmasi), old plan/fokus, pastda vazifalar paneli.
- **Grafik terminal:** oyna ichida haqiqiy EL0 foydalanuvçi terminali
  (`/dasturlar/terminal`) quvurlar orqali işlaydi — oddiy terminal emulyatori
  (bola stdin/stdout quvurlarga ulanadi, GUI I/O ni haydaydi, ANSI tozalaşni tuşunadi);
  2000 qatorlik aylantiriş tarixi va uzun qatorlarni öraş.
- **Ilovalar:** Matn muharriri (`~/qaydlar.txt` ni saqlaydi), Soat (jonli vaqt),
  Rasm köruvçi (namunaviy "Zamin" manzarasi), Fayllar, Haqida.

Klaviatura va sichqoncha — özimiz yozgan virtio-keyboard / virtio-tablet drayveri.
GPU bölmasa, tizim matn rejimida (UART terminali) işlayveradi.

## Backend mustahkamlaş (xavfsizlik va işonçlilik)

Grafikadan oldin backend 11 ta yönalişda mustahkamlandi:

1. TCP ulanişlari jarayonga bogʻlandi (boşqa jarayon öqiy olmaydi), jarayon tugaganda yopiladi
2. Qafas (sandbox) endi tarmoqni ham tösadi
3. ARP keşi eskiradi (60 s)
4. TCP qayta jönatiş (RTO, yöqolgan segmentlar tiklanadi)
5. ZaminFS saqlaş xatosida bloklar qaytariladi (oqmaydi)
6. Talab böyiça sahifalash (demand paging): xotira faqat tegilganda ajratiladi
7. Signallar (SYS_SIGNAL, SIG_TERM/KILL/USER), kutişlar signal bilan uziladi
8. Rejalaştiruvçi: yadro mosligi (affinity) + ish öğirlaş
9. Köp foydalanuvçi, fayl ruxsatlari, jarayon egasi (avval qöşilgan)
10. FAT16/FAT32 öqiş (/fat)
11. TLS 1.3 (HTTPS) — şifrlangan kanal

Keyin yana uchta yönaliş qoşildi:

12. **KASLR:** yadro steklari joylaşuvi har yuklanişda tasodifiy (1 GiB sohada
    16320 xil joy, ~14 bit entropiya). Qaytiş manzillari saqlanadigan eng muhim
    yadro sohasi hujumçi uchun oldindan bilib bölmaydigan boʻladi.
13. **FAT yoziş:** ikkinchi diskka fayl yaratiş/qayta yoziş (FAT16/FAT32) —
    boʻsh klasterlarni topadi, zanjirni bogʻlaydi, FAT nusxalarini va 8.3 papka
    yozuvini yangilaydi. Natija standart FAT drayverlari öqiy oladigan haqiqiy FAT.
14. **X.509 sertifikat tahlili:** TLS qöl alişuvida server sertifikati tekşiriladi —
    DER/ASN.1 tahlil, amal muddati (notBefore/notAfter) va host nomi (CN + SAN,
    `*.` joker). Mos kelmasa ulaniş rad etiladi. *Eslatma:* imzo zanjiri (CA ildiz
    işonçi) hali tekşirilmaydi — bu hujjatlaştirilgan keyingi qadam. Tahlilçi
    haqiqiy sertifikatlar (ISRG Root X1 — RSA, USERTrust ECC — ECDSA) bilan sinaldi.

Yadro öz-özini tekşirişi (yuklanişda `[test]`): heap, MMU, W^X, PAN, kripto,
X.509, rasm (15 format), audio (WAV/FLAC/MP3/OGG), video (MJPEG/AVI), taymer, KASLR,
rejalaştiruvçi, SMP, mutex, disk, fuzz, stek qörğoni, foydalanuvçi rejimi, va
(ikkinchi disk bölsa) FAT yoziş.
Tizim çaqiruvlari fuzz-sinovi (15000 tasodifiy çaqiruv) har yuklanişda ötadi.

## Avtonom agent (Claude Code supervisori)

Loyiha tashqi supervisor orqali avtonom rivojlantirilişi mumkin:
`TAHLIL → REJA → BAJARIŞ → SINOV → TUZATIŞ → TEKŞIRUV → KEYINGI`.

| Fayl | Vazifasi |
|---|---|
| `scripts/agent/supervisor.py` | Sikl, holat (`.agent/state.json`), lock, limitlar, tiklaş |
| `scripts/agent/guard.py` | Billing/auth himoyasi — **fail-closed** |
| `scripts/agent/verify.sh` | Mustaqil tekşiruv: build (0 ogohlantiriş) + QEMU yuklaniş, self-testlar |
| `.agent/CONTEXT.md`, `.agent/tasks.json`, `.agent/config.json` | Doimiy xotira, vazifalar, sozlamalar |

**Faqat obuna (zero qöşimça tölov):** har bir Claude çaqiruvidan oldin `guard.py`
tekşiradi — `claude auth status` → `oauth_token` + `firstParty`; muhitda
`ANTHROPIC_API_KEY`/`ANTHROPIC_AUTH_TOKEN`/Bedrock/Vertex/Foundry yöq; hech bir
`settings.json` da `apiKeyHelper` yöq; `ANTHROPIC_BASE_URL` faqat rasmiy;
qöşimça foydalaniş (extra usage) öçirilgani tasdiqlangan; buyruqda `--fallback-model`
yöq. Bola jarayon tozalangan muhitda işlaydi. Birorta şart noaniq bölsa — sikl
boşlanmaydi. Obuna limiti belgisi çiqsa — darhol `.agent/HALT` yoziladi, qayta urinmaydi,
faqat qölda `start.sh --clear-halt` bilan davom etadi. Billing sozlamalari hech qaçon özgartirilmaydi.

Agent `guard.py`, `supervisor.py`, `start/stop/status.sh`, `.agent/config.json` va `.gitignore` ni
özgartirsa — supervisor ularni avtomatik qaytaradi (billing himoyasini agent yumşata olmaydi).

Vazifalar tugasa, agent özi loyihani (yöl xaritasi, git tarixi, kod) faqat öqib
keyingi to'plamni rejalaştiradi (`plan_size` ta vazifa + "Bosqich yakuni: versiyani oşiriş");
reja JSON tekşiriladi, takrorlar rad etiladi. `.agent/tasks.json` dagi `plan_notes` — reja uçun eslatmalar.

Vazifa bajarilgan deb faqat `verify.sh full` ötsa va özgariş bölsa hisoblanadi
(agentning "TASK_DONE" deyişi yetarli emas); keyin supervisor commit va `main` ga push qiladi.

```bash
scripts/agent/start.sh                 # fon rejimida boşlaş (avval himoya tekşiriladi)
scripts/agent/start.sh --fg --max-cycles 1
scripts/agent/status.sh                # holat va vazifalar
scripts/agent/stop.sh                  # muloyim: joriy sikl tugagaç
scripts/agent/stop.sh --now            # darhol (keyingi startda tiklanadi)
scripts/agent/start.sh --clear-halt    # limit/billing töxtaşidan keyin qölda ruxsat
python3 scripts/agent/guard.py         # faqat himoyani tekşiriş
```

Sinovlar (soxta `claude`, pul sarflamaydi: `scripts/agent/test/fake_claude.py`):
avtomatik davom etiş, `kill -9` dan keyin tiklaş, limit → HALT (1 ta çaqiruv, qayta urinmaydi),
API kalit / apiKeyHelper / boşqa BASE_URL → rad etiladi, 3 ketma-ket tekşiruv xatosi → töxtaş.

## Versiyalaş

Joriy versiya: **0.0.44**. Versiya har bir özgarişda emas, faqat işlaydigan
bosqiç (etap) yakunlanganda kötariladi.
- 0.0.2 — toʻliq grafik muhit (kiriş, oynada haqiqiy EL0 terminal, ilovalar)
  va backend mustahkamlaş (KASLR, FAT yoziş, X.509 tahlili).
- 0.0.3 — tiniq (anti-aliased) masshtablanadigan grafika, mac uslubidagi UI
  (yumaloq oynalar, dok, ikonalar), har qanday ekran ölçamiga moslaşuv.
- 0.0.4 — fayllar bilan işlaş: Fayllar menejeri (tur tanib oçadi) va rasm
  köruvçi; PNG/JPEG/GIF/BMP/QOI/PNM dekoderlari (noldan).
- 0.0.5 — vektor va hujjat formatlari (noldan): SVG, PDF, EPS/AI, DXF, WMF/EMF,
  CDR; umumiy vektor rasterizator. Qoşimça raster: TGA, PCX, ICO/CUR, APNG.
- 0.0.6 — vektor hujjatlarda matn (SVG/PDF/EPS), harakatli rasm (GIF animatsiya
  oʻynatiş), audio (WAV/AIFF dekoder + toʻlqin köruvchi va ijro boshi).
- 0.0.7 — haqiqiy övoz çiqariş: virtio-sound drayveri (PCM, koʻp navbat).
- 0.0.8 — FLAC (yöqotişsiz audio) va APNG (harakatli PNG) dekoderlari.
- 0.0.9 — **MP3** (MPEG-1 Layer III) dekoderi va kengaytirilgan WAV kodeklari
  (μ-law/A-law/ADPCM); **video**: MJPEG/AVI dekod, MP4/MOV/MKV/WebM taniş.
  Barça media dekoderlari ffmpeg bilan tekşirilgan.
- 0.0.10 — **OGG/Vorbis** to'liq dekoderi (noldan): kodkitoblar, floor1,
  residue, kanal birikuvi, teskari MDCT. ffmpeg bilan aniq mos (korr. 1.0000).
- 0.0.11 — **Ish stoli qayta dizayni**: rasm fon (ichki JPEG dekoder bilan),
  yuqori menyu (menyular + holat belgilari + sana), oʻng vidjetlar paneli
  (ob-havo, kalendar, pleer, CPU/RAM/Disk halqalari), 10 ta rangli dok ikonasi.
- 0.0.12 — **Ilovalar qayta chizildi**: Fayllar (yon panel + grid + rasm eskizlari),
  Terminal (rangli prompt, blok kursor), Matn muharriri (qator raqamlari), Soat
  (analog siferblat), Musiqa pleeri (muqova + toʻlqin), Sozlamalar, Brauzer, Savat,
  Haqida (Zamin logosi). UI matnlari yangi alifboda.
- 0.0.13 — **Menyular va interaktiv vidjetlar**: Ilovalar/Joylar/Tizim oçiladigan
  menyulari (qayta yuklaş/öçiriş bilan), kalendarda oylar almaşadi, pleer haqiqiy
  kuyni chaladi ("Zamin kuyi", Karplus-Strong sintezi), CPU/Disk halqalari haqiqiy
  oʻlçovlardan; yangi qulf ekrani (fon rasmi + soat).
- 0.0.14 — **Oyna boshqaruvi**: sariq — dokka yashiriş, yashil — kattalashtiriş/qaytariş,
  hover belgilari (× − +), burçakdan ölçamni özgartiriş, dok ikonasi oçiq oynani qaytaradi.
- 0.0.15 — **Ish stoli ikonalari** (uy papkalari; bir marta — tanlaş, ikki marta — oçiş)
  va **oyna animatsiyalari** (oçiliş, yashiriş, qaytariş, kattalaştiriş).
- 0.0.16 — **Klaviatura yorliqlari** (Alt+Tab almaştirgiç, Alt+W/M/F) va
  **bildirişnomalar** (toastlar + tarix paneli, `gui::notify` API).
- 0.0.17 — **Tezkor qidiruv** (Alt+Space): ilovalar, fayllar, kalkulyator, tizim amallari;
  klaviatura toʻliq US belgilari bilan (Shift+raqam, qavslar va h.k.).
- 0.0.18 — **Jonli Sozlamalar**: fon rasmi (foto + 3 protsedural) va asosiy rang tanlaş,
  diskka saqlaş; Tarmoq/Övoz/Foydalanuvçilar/Xavfsizlik bölimlari haqiqiy maʼlumot bilan.
- 0.0.19 — **Kontekst menyulari** (öng tugma: Fayllar, ish stoli), **öz rasmini fon qilish**,
  yangi papka va öçiriş, eskizlar keşi, Rasmlar'da yangi namuna foto (saroy.jpg).
- 0.0.20 — **Fayl boshqaruvi va yangi ilovalar**: haqiqiy Savat (tiklaş/böşatiş),
  nomini özgartiriş (`fs::rename`), nusxa/kesiş/joylaş, klaviatura bilan tanlaş;
  **Kalkulyator**, **Tizim monitori** (CPU grafigi, jarayonlar, tugatiş); rasm
  köruvçida oldingi/keyingi, video pleerda ijro/pauza va progress; 12 ta dok ikonasi.
- 0.0.21 — **Ish unumdorligi**: oyna yopiştiriş (yarim/toʻliq ekran), sarlavhani ikki marta
  bosiş, fayllarni sudrab tashlaş (papka, yon panel, savat), ekran rasmi (PNG kodlovçi noldan),
  haqiqiy kursorli matn muharriri, AltGr bilan oʻzbekça harflar, Boşqotirma öyini.
- 0.0.22 — **Haqiqiy brauzer**: HTTP/1.1 + HTTPS (öz TLS 1.3) va HTML tahlilçi/joylaşuv —
  haqiqiy internet sahifalari oçiladi; **Chizma** (PNG saqlaş), Soatda **sekundomer** va
  **taymer**, dok kontekst menyusi.
- 0.0.23 — **Internet**: noldan **JavaScript** interpretatori (DOM, hodisalar, taymerlar),
  **CSS** (tashqi va ichki uslublar, kaskad, meros), sahifadagi **rasmlar**, **fonda yuklash**
  (ekran qotmaydi), fayl **yuklab olish**, F12 konsol; TCP tiqilishi va ARP-qulf xatolari
  tuzatildi, yadro steklari 60 KiB.
- 0.0.24 — **Interaktiv veb**: formalar (GET/POST, matn/parol/belgilash/textarea, klaviatura bilan
  to'ldirish), `fetch()` + Promise + `JSON.parse`, CSS quti modeli (margin/padding/border/
  radius/max-width), `zamin://tarix`, HTTP POST.
- 0.0.25 — **To'liqroq veb**: CSS flex/grid va jadvallar (rekursiv ustunli joylashuv), `>`
  tanlagichi, `async/await`, `localStorage`, cookie (HTTP va `document.cookie`), to'liq DOM
  (innerHTML bilan HTML, createElement/appendChild, querySelectorAll, classList, hodisa
  qalqishi), `<select>`, brauzer tablari.
- 0.0.26 — **To'liq HTML**: barcha matn teglari (haqiqiy qalin/kursiv, chiziqlar, sub/sup, kbd, mark),
  ro'yxat turlari, dl, details/summary, jadval atributlari, ichki SVG va data: URI, media/iframe
  kartochkalari, radio/label/range/color/progress/meter, #yakorlar, base/meta refresh,
  windows-1251/latin-1, ~250 nomli belgi; shrift 686 belgigacha kengaytirildi.
- 0.0.27 — **Avtonom agent + veb maket**: obuna-only supervisor (fail-closed billing himoyasi);
  agent 8 siklda bajardi — jadval rowspan, CSS position/float, @media va :hover, canvas 2D,
  dir=rtl va text-align (justify), localStorage/cookie diskda (~/.zamin/), haqiqiy iframe
  (srcdoc va bir xil manba), audio ijro (virtio-sound) va video poster; self-testlar 27 ta.
- 0.0.28 — **Sayqal**: yumaloq burçaklardagi qora “tişçalar” tuzatildi (aniq qamrov, 9473 sinov);
  terminalda buyruqlar tarixi (↑/↓, ~/.zamin/terminal_tarix) va Tab bilan töldiriş, 2000 qatorlik
  aylantiriş tarixi va uzun qatorlarni öraş; muharrirda bekor qiliş/qaytariş (Alt+Z / Alt+Shift+Z)
  va qidiruv (Alt+F); CSS linear-gradient, box-shadow, height/min-height, line-height va
  text-transform (Ş/Ö/Ğ/Ç va kirill bilan). Skrinshot: `docs/sayqal-0.0.28.png`.
- 0.0.29 — **Iş muhiti**: tizim almaşuv buferi; matn muharririda matn tanlaş (Shift+strelkalar,
  siçqonça) va Alt+C/X/V; terminalda siçqonça bilan tanlaş, nusxa oliş va joylaş; Fayllar
  menejerida röyxat körinişi (nom, hajm, sana, tur) va ustun böyiça saralaş; Sozlamalar → Ovoz:
  ovoz balandligi slayderi va ovozsiz rejim; yumaloq burçaklar qayta tekşirildi; CSS overflow:
  hidden/auto, white-space: nowrap/pre/pre-line, text-overflow: ellipsis va opacity.
  Skrinşotlar: `docs/ish-muhiti-0.0.29.png`, `docs/ish-muhiti-fayllar-0.0.29.png`.
- 0.0.30 — **Barqarorlik va boşqaruv**: yumaloq burçaklar tekşiruvi (`check_corners.py`) endi
  `verify.sh full` da regressiya sinovi; içma-iç blok konteynerlari (ota blok foni, çegarasi va
  padding'i bola bloklarni örab oladi); grafik terminalda Ctrl tugmasi (Ctrl+C — dasturni töxtatiş,
  Ctrl+L, Ctrl+U, Ctrl+D); Sozlamalar → Foydalanuvçilar: parolni özgartiriş va yangi hisob qöşiş
  (admin); Fayllar menejerida nom böyiça tezkor filtr va bosiladigan yöl bölaklari; CSS maxsus
  xossalar `var(--x)` va `calc()`. Skrinşot: `docs/barqarorlik-0.0.30.png`.

- 0.0.31 — **VPS porti** (Netcup ARM kabi ARM64 VPS uçun, Linux siz): yadro UEFI ilovasi
  (`BOOTAA64.EFI`) böla oladi; GICv3 uzilişlar kontrolleri (GICv2 ham qoldi); virtio-pci
  transporti (disk, tarmoq, GPU, klaviatura/sichqoncha, rng); DTB bölmasa ACPI zaxira yöli
  (RSDP/XSDT, MADT, MCFG, SPCR, GTDT); GPT disk obrazi (ESP + Zamin maʼlumot bölimi) va
  Rescue tizimidan örnatiş skripti (`scripts/vps/yoz.sh`). Release yiğişi endi thin LTO bilan
  (töliq LTO JS çaqiruvi stekini ~4.5 KiB ga oşirib, `--release` obrazida self-test yiqilardi).
  Skrinşot: `docs/vps-0.0.31.png` (release obrazi, qayta yuklanişdan keyingi kiriş ekrani).
- 0.0.32 — **VPS konsoli va iş muhiti**: yumaloq burçaklar VPS ekran ölçamlarida (1024×768,
  1920×1080) va UEFI+ACPI yölida qayta tekşirildi; xHCI USB kontrolleri va USB HID
  klaviatura/planşet (boot protokoli) — Netcup VNC kirişi uçun; virtio-gpu bölmasa UEFI GOP
  framebuffer zaxira ekrani va `-cpu neoverse-n1` mosligi; Sozlamalar → Tarmoq: statik IPv4
  (IP, niqob, şlyuz, DNS) yoki DHCP, diskka saqlanadi; CSS tanlagiçlar `>`, `+`, `~`,
  `[atribut]`, `:first-child`, `:last-child`, `:nth-child(an+b)`, `:not()`. Skrinşotlar:
  `docs/vps-usb.png`, `docs/vps-gop.png`, `docs/settings-network.png`, `docs/web-selectors.png`,
  `docs/web-corners-1920.png`.
- 0.0.33 — **VPS mustahkamligi va iş muhiti**: yumaloq burçaklar UEFI GOP framebuffer
  (ramfb, BGRX/RGBX, qator qadami ≠ en×4) va `-cpu neoverse-n1` da qayta tekşirildi — töq
  piksel 0; ACPI yölida haqiqiy sana va vaqt (UEFI GetTime → ARM taymer, PL031 zaxirasi);
  virtio-scsi-pci disk drayveri (INQUIRY, READ CAPACITY, READ/WRITE(10/16), Netcup «SCSI»
  kontrolleri); terminal buyruqlari `nusxa`, `köçir`, `qidir`, `bosh`, `oxir`, `hajm`
  (cp/mv/grep/head/tail/wc, uç tilli); Zamin paneli tezkor sozlamalari (övoz slayderi,
  tarmoq holati, Qulflaş / Qayta yuklaş / Öçiriş). Skrinşotlar: `docs/web-corners-gop.png`,
  `docs/terminal-buyruqlar.png`, `docs/panel-tezkor.png`.
- 0.0.34 — **VPS boşqaruvi va terminal ranglari**: quvvat tugmasi orqali muloyim öçiriş
  (ACPI GED / ACPI0013 va DTB PL061 gpio-keys — Netcup SCP «Shutdown (ACPI)», QMP
  `system_powerdown` bilan sinaladi); IPv6 asosi (NDP, ICMPv6 echo, EUI-64 link-local, SLAAC
  va Sozlamalardan statik IPv6 /64 + şlyuz, diskka saqlanadi); grafik terminalda ANSI SGR
  ranglari (30–37, 90–97, 40–47, 100–107, qalin, tiklaş) — rangli `ls` va xato çiqişi, `rang`
  buyruği; brauzerda CSS `display: inline-block` (vertical-align bilan) va `visibility: hidden`;
  Fayllar menejerida «Xususiyatlar» oynasi (hajm, tur, egasi, ruxsatlar, vaqtlar, ruxsatlarni
  özgartiriş); yumaloq burçaklar qorong'i sahifa foni va qorong'i mavzuda qayta tekşirildi.
  Skrinşotlar: `docs/terminal-rang.png`, `docs/web-inline.png`, `docs/fayl-xususiyat.png`,
  `docs/settings-network.png`, `docs/corners-dark.png`.
- 0.0.35 — **VPS tayyorgarligi va ish muhiti**: har burçakka alohida va foizli
  `border-radius` (50% — doira); katta VPS (8 GiB RAM, 8 vCPU) da UEFI + ACPI yuklaniş (4 GiB
  dan yuqoridagi xotira, 8 yadro stegi); SNTP bilan vaqt sinxronlaşi va Sozlamalar → «Sana va
  vaqt» (NTP server, DHCP option 42, vaqt mintaqasi UTC−12…UTC+14); terminalda `;`, `&&`,
  `||` zanjiri, `$?`, `*`/`?` glob, `rost`/`yolğon`; brauzerda CSS `z-index`, `box-sizing`
  (`content-box` / `border-box`), `list-style-type`, `::before` / `::after` (`content`,
  `attr()`, quotes, bezak bloki) va `letter-spacing`; JS interpretatori steki kiçraytirildi
  (yangi Rust bilan rekursiya qayta işlaydi). Skrinşotlar: `docs/settings-time.png`,
  `docs/web-qatlam.png`, `docs/web-psevdo.png`, `docs/web-radius.png`.
- 0.0.36 — **Server tomoni**: yadro TCP stegida passiv ochiliş (`listen`/`accept`, navbat,
  yopiq portga RST, tartib raqami tekşiruvi, oqim nazorati, yopişda tasdiq kutiş; 1024 dan
  kiçik port — administratorga); `veb` — statik HTTP/1.1 fayl serveri (GET/HEAD, index.html,
  MIME, papka röyxati, 301/403/404/405, `..` himoyasi); **xizmatlar** — yuklanişda kirişsiz
  avtomatik işga tuşadigan, kuzatiladigan va qayta tuşiriladigan fon dasturlari (`xizmat`,
  jurnal, 60 s / 5 çeklovi); terminalda `$NOM`/`${NOM}`, `!!`/`!N`/`!söz` va `tarix`.
  Sinov: `seriya_veb.py` — xostdan QEMU hostfwd orqali 30 tekşiruv (katta fayl bayt-bayt,
  qayta yuklanişdan keyin xizmat).
- 0.0.37 — **Mahalliy sayt**: `veb` har ulanişga alohida oqim (8 tagaça) va HTTP/1.1
  keep-alive; yadroda TCP böş `send` holatni tekşiradi (yopilgan ulaniş server oqimini 5 s
  band qilmaydi); **loopback** — 127.0.0.0/8 va öz IP: OS içidagi mijoz öz serveriga ulanadi
  (TCP/UDP/ICMP, `localhost`); `yukla http://host:port/yöl`; brauzer `http://127.0.0.1:8080/`
  ni `veb` xizmatidan oçadi. Sinov: `seriya_veb.py` 39 tekşiruv, `verify.sh mahalliy`
  (GUI, surat `docs/web-mahalliy.png`).
- 0.0.38 — **Zamonaviy JavaScript**: destrukturlash, standart/`...rest` parametrlar, `switch`,
  obyekt spread va hisoblangan kalitlar, `??=`/`||=`/`&&=`; `class` (`extends`, `super`, `static`,
  `get/set`, `#xususiy`), leksik `this`; noldan **RegExp dvigateli** (`src/regex.rs`, 25 self-test)
  va satr usullari bilan; `Map/Set`. Brauzer: jadval qismlariga `innerHTML`, `border-collapse`,
  `border-spacing`; `zamin://js2` sinov sahifasi (14/14) va README moslik jadvali.
- 0.0.39 — **HTML to'liq**: HTML5 nazarda tutilgan yopilishlar (`td/tr/li/dt/dd/p`, sarlavha, `a`),
  "iflos" HTMLga bardosh (matndagi `<`, atributdagi `>`, BOM, `&amp` nuqta-vergulsiz, maxsus
  elementlar), qolgan teglar (`dialog`, `ruby`, `bdo`, `xmp/plaintext`, `frameset`, `marquee`, `nobr`…);
  `zamin://html2` sahifasi, 59 holatli `[ok] HTML bardoshi` self-testi.
- 0.0.40 — **CSS3 bir bosqichda**: `transform` (translate/scale/rotate/matrix), `@keyframes` +
  `animation`, `transition` (hover/classList), vaqt funksiyalari (`cubic-bezier`, `steps`),
  `position: sticky`, `flex-wrap`/`flex-flow`, `align-items`, `aspect-ratio`, `object-fit`,
  `text-shadow`, `@supports/@layer/@container`; `zamin://css3` sahifasi, 21 holatli `[ok] CSS3` self-testi.
- 0.0.41 — **CSS to'liq (2-bosqich)**: `filter` (rasmlarga ham), `:is/:where`, forma holatlari
  (`:checked`, `:disabled`…), tomonlama chegaralar, `outline`, `clip-path`, `font-family: monospace`,
  `small-caps`, `text-indent`, `order`, `align-self`, `space-around/evenly`, auto-fill grid;
  `zamin://css4` sahifasi, 18 holatli `[ok] CSS to'liq` self-testi.
- 0.0.42 — **CSS 3-bosqich**: `padding/margin` 2–4 qiymatli, `background-image` (size/position/repeat),
  `dashed/dotted`, CSS hisoblagichlari (`counter()`), grid `span`, `:has()`, `:focus/:focus-within`,
  `filter: blur`; `zamin://css5` sahifasi, 25 holatli `[ok] CSS quti` self-testi.
- 0.0.43 — **CSS yakuniy**: qolgan selektorlar (`*-of-type`, `:empty`, `:target`, `:active`,
  `::first-letter/::marker/::placeholder`), zamonaviy rang funksiyalari, `min/max/clamp`, radial/conic
  gradientlar, `flex-basis`, `line-clamp`, ustunlar, `text-decoration` uslublari, `outline-offset`,
  `backdrop-filter`, `mix-blend-mode`, `skew`/3D, gradient matn, **`@font-face`** (o'z TTF/WOFF
  rasterizatori), at-qoidalar (`@supports`, `@container`, `@scope`, `@property`, `@counter-style`,
  `@import`); `zamin://css6` sahifasi, 71 holatli `[ok] CSS yakuniy` self-testi.
- 0.0.44 — **Veb to'liq (HTML + CSS + JS)**: CSS qoldiqlari (`::first-line`, `@layer` tartibi, `perspective`);
  JS tili — generatorlar va async generatorlar, `Symbol`/iteratorlar, yorliqli `break`, `BigInt`, `Proxy/Reflect`,
  modullar (`import/export`, dinamik `import()`); kutubxona — typed arrays, `DataView`, `TextEncoder`, `Intl`,
  `WeakRef`, `structuredClone`; DOM daraxti va hodisalar (klaviatura, sichqoncha, bubbling, `CustomEvent`);
  Web API — `requestAnimationFrame`, `XMLHttpRequest`, WebSocket, Observerlar; veb komponentlar (`<template>`,
  custom elements, shadow DOM, `<slot>`); WOFF2 (o'z Brotli) va CFF shriftlar; `<video>` — o'z VP8 dekoderi,
  WebM demultipleksori, Vorbis ovoz, boshqaruv paneli; `zamin://web7` sahifasi.

Versiya `Cargo.toml` da saqlanadi va yadro işga tuşganda ekranga çiqadi.
