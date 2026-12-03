#!/usr/bin/env bash
# Zamin OS — mustaqil tekşiruv (supervisor "DONE" ga ishonmaydi, şuni işlatadi).
#   verify.sh quick — yiğiş: xato va ogohlantirish yöq
#   verify.sh full  — + QEMU da (grafikasiz) yuklaniş: barça self-test [ok], panic yöq;
#                     + seriya qobiq: nusxa/köçir/qidir/bosh/oxir/hajm (seriya_qobiq.py)
#                     + veb server: TCP server + `veb` HTTP, xostdan sörovlar (seriya_veb.py)
#                     + mahalliy sayt (GUI): xizmat + loopback → brauzerda http://127.0.0.1:8080/
#                     + grafik terminal ranglari: `ls /`, `rang`, xato — piksel tekşiruvi (shot.py PIXCHECK)
#                     + brauzer sahifalari surati: yumaloq burçaklarda töq piksel yöq
#                     + pci sinovi (DTB + virtio-pci, GICv2/GICv3)
#                     + vps sinovi (UEFI firmware örnatilgan bölsa)
#                     + quvvat tugmasi (vps_power.py): QMP system_powerdown → ACPI GED (UEFI + ACPI)
#                       va PL061 gpio-keys (-kernel + DTB) → disk sinxronlandi → QEMU özi çiqadi (kod 0)
#                       15 s içida → qayta yuklanişda sozlamalar, ZaminFS va fayl butun
#                     + obraz sinovi (scripts/vps/obraz.sh GPT obrazi, UEFI)
#   verify.sh vps   — yiğiş + UEFI yuklaniş (Netcup ARM VPS ga öxşaş): BOOTAA64.EFI FAT32
#                     diskda, virt,gic-version=3, QEMU_EFI.fd, virtio-*-pci qurilmalar —
#                     til tanlaş ekranigaça, panic yöq, PCI disk uzilişi işlaydi; GICv3 da
#                     SGI (barça yadrolar), seriya klaviatura uzilişi ("3" → English sozlaş),
#                     virtio-gpu/keyboard/tablet-pci, virtio-net/rng-pci;
#                     ACPI zaxira yöli (DTB yöq): RSDP/XSDT, MADT (GIC, CPU lar), GTDT (taymer),
#                     SPCR (UART), MCFG (ECAM) — GICv3/4 CPU va GICv2/2 CPU; + acpi=off (UEFI + DTB);
#                     haqiqiy vaqt: 'Vaqt manbai: UEFI|PL031, YYYY-…' (yil ≥ 2025);
#                     + USB kiriş: qemu-xhci + usb-kbd + usb-tablet (QMP send-key / input-send-event)
#                     + -cpu neoverse-n1 (Netcup Ampere: RNDR/PAuth/BTI/MTE yöq, ID_AA64* hisoboti)
#                     + GOP zaxira ekran: virtio-gpu yöq, -device ramfb → UEFI GOP framebuffer
#                       (jurnalda 'GOP: WxH, format …', screendump bir rangli emas, docs/vps-gop.png)
#                     + SCSI disk kontrolleri (Netcup SCP "SCSI"): virtio-scsi-pci + scsi-hd (GPT obrazi,
#                       ESP ham shu diskda) — 'virtio-scsi: LUN 0, N sektor', GPT bölimi, sozlaş ustasi
#                       diskka yozadi, qayta yuklanişda öqiladi (jurnal: verify-vps-scsi-{1,2}.log)
#   verify.sh obraz — yiğiş + scripts/vps/obraz.sh: bitta GPT disk (ESP + Zamin bölimi), UEFI
#                     (QEMU_EFI.fd -bios yoki AAVMF pflash), GICv3, faqat virtio-*-pci: GPT bölimi
#                     topiladi, grafik ekran (virtio-gpu), DHCP; sozlaş ustasi oxirigaça → sozlamalar
#                     Zamin bölimiga yoziladi (MBR/GPT butun) → qayta yuklanişda diskdan öqiladi
#   verify.sh tarmoq — yiğiş + Sozlamalar → Tarmoq (GUI, QMP): "Qölda" → 10.0.2.15/24, şlyuz 10.0.2.2,
#                     DNS 10.0.2.3, IPv6 fec0::10/64 + şlyuz fe80::2 → "Qöllaş" (diskka saqlanadi) → qayta yuklanişda DHCP sörovisiz
#                     statik manzil, ping şlyuz va DNS muvaffaqiyatli; surat docs/settings-network.png
#   verify.sh ipv6  — yiğiş + QEMU -netdev user,ipv4=on,ipv6=on: self-test [ok] IPv6, link-local (EUI-64),
#                     RA → SLAAC fec0::…/64, seriya qobiqda 'ping fec0::2' va 'ping fe80::2' javob oladi,
#                     IPv4 'ping 10.0.2.2' ham ötadi (scripts/agent/ipv6_sinov.py)
#   verify.sh pci   — yiğiş + -kernel (DTB ECAM) GICv2 va GICv3 da faqat virtio-*-pci qurilmalar
# Çiqiş kodi 0 — ötdi. Natija qisqa matn sifatida stdout ga.
set -uo pipefail
cd "$(dirname "$0")/../.."
MODE="${1:-quick}"
LOG_DIR=".agent/logs"; mkdir -p "$LOG_DIR"
BUILD_LOG="$LOG_DIR/verify-build.log"

if ! cargo build >"$BUILD_LOG" 2>&1; then
    echo "FAIL build: $(grep -m3 -E '^error' "$BUILD_LOG" | tr '\n' ' ')"; exit 1
fi
WARN=$(grep -cE '^warning' "$BUILD_LOG" || true)
if [ "$WARN" -gt 0 ]; then
    echo "FAIL warnings=$WARN: $(grep -m3 -A2 -E '^warning' "$BUILD_LOG" | tr '\n' ' ' | cut -c1-400)"; exit 1
fi
[ "$MODE" = "quick" ] && { echo "OK build (0 warnings)"; exit 0; }

# --- VPS (UEFI) sinovi: ESP disk (EFI/BOOT/BOOTAA64.EFI) + tizim diski, faqat PCI qurilmalar ---
#   vps_test [GIC] [SMP] [MACHINE_QÖŞIMÇA] — standart: 3 4 "" (ACPI rejimi: EDK2 ACPI berganda
#   DTB yaşiriladi → yadro RSDP/XSDT, MADT, GTDT, SPCR, MCFG dan qurilma tavsifini yasaydi).
#   MACHINE_QÖŞIMÇA=",acpi=off" — firmware ACPI bermaydi, DTB beradi (UEFI + DTB yöli).
#   4-parametr CPU (standart max): neoverse-n1 — Netcup ARM (Ampere Altra) ga öxşaş, v8.2:
#   RNDR/PAuth/BTI/MTE yöq — yadro 'max' imkoniyatlariga yaşirin tayanmasligi tekşiriladi.
vps_test() {
    local g=${1:-3} smp=${2:-4} mx=${3:-} cpu=${4:-max} mem=${5:-1G}
    local tag="GICv$g, $smp CPU${mx:+, ${mx#,}}"
    [ "$cpu" = max ] || tag="$tag, -cpu $cpu"
    [ "$mem" = 1G ] || tag="$tag, $mem RAM"
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel
    local fw="" f
    for f in /usr/share/qemu-efi-aarch64/QEMU_EFI.fd /usr/share/AAVMF/AAVMF_CODE.fd; do
        [ -f "$f" ] && { fw=$f; break; }
    done
    [ -n "$fw" ] || { echo "SKIP vps: UEFI firmware yöq (qemu-efi-aarch64)"; return 2; }
    local esp sys log=$LOG_DIR/verify-vps.log
    [ "$g$smp$mx$cpu$mem" = 34max1G ] || log=$LOG_DIR/verify-vps-gic$g-smp$smp${mx//[^a-z]/}${cpu/#max/}${mem/#1G/}.log
    esp=$(mktemp /tmp/zamin-esp-XXXX.img); sys=$(mktemp /tmp/zamin-vps-XXXX.img)
    if ! sh scripts/efi/mkesp.sh "$kernel" "$esp" >"$LOG_DIR/verify-mkesp.log" 2>&1; then
        echo "FAIL vps ($tag): ESP yasalmadi ($(tail -1 "$LOG_DIR/verify-mkesp.log"))"; rm -f "$esp" "$sys"; return 1
    fi
    truncate -s 128M "$sys"; : >"$log"
    # stdin — FIFO: til tanlaş ekranida "3" yuboriladi (PL011 uzilişi GICv3 orqali)
    local fifo; fifo=$(mktemp -u /tmp/zamin-vps-in-XXXX); mkfifo "$fifo"
    sleep 200 >"$fifo" &
    local holder=$!
    timeout 150 qemu-system-aarch64 -machine virt,gic-version=$g$mx -cpu "$cpu" -m "$mem" -smp $smp -nographic \
        -bios "$fw" \
        -drive "file=$esp,if=none,format=raw,id=esp" -device virtio-blk-pci,drive=esp,bootindex=0 \
        -drive "file=$sys,if=none,format=raw,id=sys" -device virtio-blk-pci,drive=sys \
        -device virtio-rng-pci -nic user,model=virtio-net-pci \
        -device virtio-gpu-pci -device virtio-keyboard-pci -device virtio-tablet-pci <"$fifo" >"$log" 2>&1 &
    local qpid=$! res="FAIL vps ($tag): timeout (til tanlaş ekrani çiqmadi, qarang $log)" sent=0
    for _ in $(seq 1 140); do
        sleep 1
        if grep -qaiE 'panic|yiqildi' "$log"; then
            res="FAIL vps ($tag): $(grep -aiE -m2 'panic|yiqildi' "$log" | tr -d '\r' | tr '\n' ' ' | cut -c1-300)"; break
        fi
        if [ $sent -eq 0 ] && grep -qaE 'Choose your language' "$log"; then
            printf '3\r' >"$fifo"; sent=1; continue
        fi
        if [ $sent -ge 1 ] && ! grep -qaE 'First-time setup' "$log"; then
            sent=$((sent + 1))
            [ $sent -gt 15 ] && { res="FAIL vps ($tag): seriya klaviatura uzilişi (GICv3) işlamadi — '3' qabul qilinmadi"; break; }
            continue
        fi
        if [ $sent -ge 1 ]; then
            if ! grep -qa 'UEFI: xotira xaritasi' "$log"; then res="FAIL vps ($tag): EFI yöli işlamadi (yadro boşqa yöl bilan yuklandi?)"
            elif ! grep -qaE "GICv$g" "$log"; then res="FAIL vps ($tag): GICv$g aniqlanmadi"
            elif [ -z "$mx" ] && ! grep -qaE "ACPI: RSDP v[0-9]+ → (XSDT|RSDT): .*checksum xatosi: 0" "$log"; then res="FAIL vps ($tag): ACPI RSDP/XSDT öqilmadi"
            elif [ -z "$mx" ] && ! grep -qaE "ACPI MADT: GICv$g, GICD 0x[0-9a-f]+, GIC[RC] 0x[0-9a-f]+ .* $smp ta CPU" "$log"; then res="FAIL vps ($tag): ACPI MADT (GIC, $smp CPU) notoʻgʻri"
            elif [ -z "$mx" ] && ! grep -qaE "ACPI GTDT: .*NS EL1 30" "$log"; then res="FAIL vps ($tag): ACPI GTDT taymer uzilişi öqilmadi"
            elif [ -z "$mx" ] && ! grep -qaE "ACPI SPCR: PL011 0x9000000, GSIV 33; MCFG: ECAM 0x[0-9a-f]+ " "$log"; then res="FAIL vps ($tag): ACPI SPCR/MCFG öqilmadi"
            elif [ -z "$mx" ] && ! grep -qaE "ACPI → DTB: taymer INTID 30, PSCI CPU_ON uçun $smp ta MPIDR" "$log"; then res="FAIL vps ($tag): ACPI dan yasalgan DTB (timer/cpus) notoʻgʻri"
            elif [ -n "$mx" ] && grep -qaE "DTB yo'q" "$log"; then res="FAIL vps ($tag): acpi=off da DTB topilmadi"
            elif ! grep -qaE "\[smp \] $smp ta" "$log"; then res="FAIL vps ($tag): $smp ta yadro işga tuşmadi"
            elif ! grep -qaE '\[disk\] virtio-blk' "$log"; then res="FAIL vps ($tag): virtio-blk-pci disk topilmadi"
            elif ! grep -qaE 'uziliş orqali tugadi' "$log"; then res="FAIL vps ($tag): PCI disk uzilişi sinovi ötmadi"
            elif ! grep -qaE "SGI: .*\\(GICv$g\\) — OK" "$log"; then res="FAIL vps ($tag): GICv$g SGI sinovi ötmadi"
            elif ! grep -qaE 'taymer: .* — OK' "$log"; then res="FAIL vps ($tag): taymer uzilişi sinovi ötmadi"
            elif ! grep -qaE 'kiriş: 2 ta virtio-input' "$log"; then res="FAIL vps ($tag): virtio-input-pci (klaviatura/planşet) topilmadi"
            elif ! grep -qaE '\[net \] virtio-net' "$log"; then res="FAIL vps ($tag): virtio-net-pci topilmadi"
            elif ! grep -qaE '\[gpu \] virtio-gpu' "$log"; then res="FAIL vps ($tag): virtio-gpu-pci topilmadi"
            elif ! grep -qaE 'manbalar: virtio-rng' "$log"; then res="FAIL vps ($tag): virtio-rng-pci topilmadi"
            elif ! grep -qaE 'Vaqt manbai: (UEFI|PL031), (20(2[5-9]|[3-9][0-9])|2[1-9][0-9]{2})-[0-9]{2}-[0-9]{2} ' "$log"; then res="FAIL vps ($tag): haqiqiy vaqt yöq ('Vaqt manbai:' qatori yoki yil < 2025)"
            elif ! grep -qaE '  CPU: MIDR 0x[0-9a-f]+ .*ID_AA64: PAN' "$log"; then res="FAIL vps ($tag): ID_AA64* hisoboti yöq"
            elif [ "$cpu" = neoverse-n1 ] && ! grep -qaE 'CPU: MIDR 0x414fd0c[0-9a-f] \(Neoverse-N1\).*RNDR yöq, PAuth yöq, BTI yöq, MTE yöq' "$log"; then res="FAIL vps ($tag): Neoverse-N1 ID_AA64* imkoniyatlari kutilganidek emas"
            elif [ "$cpu" = neoverse-n1 ] && ! grep -qaE '\[ok\]' "$log"; then res="FAIL vps ($tag): self-test [ok] yöq"
            elif [ "$mem" = 8G ] && ! grep -qaE '\[mem \] RAM: 0x40000000\.\.0x240000000 \(8192 MiB\)' "$log"; then res="FAIL vps ($tag): 8 GiB RAM töliq aniqlanmadi"
            elif [ "$mem" = 8G ] && ! grep -qaE 'frame allokatori: 4 GiB dan yuqoridagi sahifa 0x[0-9a-f]{9} ajratildi' "$log"; then res="FAIL vps ($tag): 4 GiB dan yuqoridagi sahifa sinovi ötmadi"
            elif [ "$mem" = 8G ] && ! grep -qaE "SGI: ($((smp - 1))|$smp) ta yadro" "$log"; then res="FAIL vps ($tag): kamida $((smp - 1)) ta yadro SGI qabul qilmadi"
            else res="OK vps ($tag): UEFI (BOOTAA64.EFI) → $(if [ -z "$mx" ]; then echo "ACPI (MADT, GTDT, SPCR, MCFG)"; else echo DTB; fi) → GICv$g (taymer, SGI, seriya klaviatura), virtio-pci (blk, net, gpu, input), sozlaş ekrani ($(grep -acE '\[ok\]|— OK' "$log") self-test)"; fi
            break
        fi
        kill -0 $qpid 2>/dev/null || { res="FAIL vps ($tag): qemu erta çiqdi"; break; }
    done
    kill $qpid 2>/dev/null; wait $qpid 2>/dev/null; kill $holder 2>/dev/null; wait $holder 2>/dev/null
    rm -f "$esp" "$sys" "$fifo"
    echo "$res"
    [[ "$res" == OK* ]]
}
# Uç xil VPS sinovi: ACPI + GICv3 (Netcup ga öxşaş), ACPI + GICv2 (MADT GICC yöli, 2 CPU),
# UEFI + DTB (acpi=off). Çiqiş: 0 — ötdi, 1 — xato, 2 — firmware yöq (ötkazib yuborildi).
vps_all() {
    local rc=0
    vps_test 3 4 || rc=$?
    [ $rc -ne 0 ] && return $rc
    vps_test 2 2 || return 1
    vps_test 3 4 ",acpi=off" || return 1
    vps_test 3 4 "" neoverse-n1 || return 1
    vps_test 3 8 "" max 8G || return 1      # Netcup: 4–8 GiB, 4–8 vCPU
    vps_usb_test || return 1
    vps_gop_test || return 1
    obraz_test scsi || return 1
}
# GOP zaxira ekran: virtio-gpu YÖQ, -device ramfb (EDK2 GOP) — surat docs/vps-gop.png
vps_gop_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel res rc
    res=$(timeout 220 python3 scripts/agent/vps_gop.py "$kernel" "$LOG_DIR/verify-vps-gop.log" docs/vps-gop.png 2>&1); rc=$?
    echo "${res:-FAIL vps-gop: timeout (qarang $LOG_DIR/verify-vps-gop.log)}"
    [ $rc -eq 2 ] && return 0
    [ $rc -eq 0 ]
}
# USB kiriş (Netcup VNC): virtio-keyboard/tablet-pci ÖRNIGA qemu-xhci + usb-kbd + usb-tablet;
# til tanlaş ekraniga QMP send-key va input-send-event (abs) — surat docs/vps-usb.png
vps_usb_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel res rc
    res=$(timeout 220 python3 scripts/agent/vps_usb.py "$kernel" "$LOG_DIR/verify-vps-usb.log" docs/vps-usb.png 2>&1); rc=$?
    echo "${res:-FAIL vps-usb: timeout (qarang $LOG_DIR/verify-vps-usb.log)}"
    [ $rc -eq 2 ] && return 0
    [ $rc -eq 0 ]
}
# Muloyim öçiriş (Netcup SCP "Shutdown (ACPI)"): QMP system_powerdown — ACPI GED va DTB gpio-keys
power_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel res rc
    res=$(timeout 480 python3 scripts/agent/vps_power.py "$kernel" "$LOG_DIR" 2>&1); rc=$?
    echo "${res:-FAIL power: timeout (qarang $LOG_DIR/verify-power-*.log)}"
    [ $rc -eq 0 ]
}
# --- VPS disk obrazi (scripts/vps/obraz.sh): bitta GPT disk — ESP + Zamin bölimi ---
#   Netcup VPS 500 ARM ga öxşaş: virt,gic-version=3, UEFI, virtio-*-pci. Ikki marta yuklanadi:
#   1) toza obraz → GPT bölimi, grafika, DHCP, sozlaş ustasi (seriya port orqali) oxirigaça;
#   2) obraz tuzilmasi tekşiriladi (MBR 0xEE, GPT sarlavhasi, bölim boşida ZAMINDSK) va
#      qayta yuklanişda sozlamalar diskdan öqiladi.
obraz_boot() { # obraz_boot IMG LOG FIFO [scsi] — QEMU ni fonda işga tuşiradi, PID → QPID
    local img=$1 log=$2 fifo=$3 ctrl=${4:-blk} fwargs disk
    # Netcup SCP: disk kontrolleri "virtio" (virtio-blk-pci) yoki "SCSI" (virtio-scsi-pci + scsi-hd)
    if [ "$ctrl" = scsi ]; then
        disk=(-device virtio-scsi-pci,id=scsi0 -drive "file=$img,if=none,format=raw,id=sys"
              -device scsi-hd,drive=sys,bus=scsi0.0)
    else
        disk=(-drive "file=$img,if=none,format=raw,id=d" -device virtio-blk-pci,drive=d)
    fi
    if [ -f /usr/share/qemu-efi-aarch64/QEMU_EFI.fd ]; then
        fwargs=(-bios /usr/share/qemu-efi-aarch64/QEMU_EFI.fd)
    else
        cp /usr/share/AAVMF/AAVMF_VARS.fd "$img.vars"
        fwargs=(-drive if=pflash,format=raw,readonly=on,file=/usr/share/AAVMF/AAVMF_CODE.fd
                -drive "if=pflash,format=raw,file=$img.vars")
    fi
    : >"$log"
    timeout 200 qemu-system-aarch64 -machine virt,gic-version=3 -cpu max -m 1G -smp 2 -nographic "${fwargs[@]}" \
        "${disk[@]}" \
        -nic user,model=virtio-net-pci -device virtio-gpu-pci -device virtio-keyboard-pci \
        -device virtio-tablet-pci -device virtio-rng-pci <"$fifo" >"$log" 2>&1 &
    QPID=$!
}
obraz_wait() { # obraz_wait LOG REGEX SEKUND — 0: topildi, 1: panic/qemu çiqdi/timeout
    local i
    for i in $(seq 1 "$3"); do
        grep -qaiE 'panic|yiqildi' "$1" && return 1
        grep -qaE "$2" "$1" && return 0
        kill -0 "$QPID" 2>/dev/null || return 1
        sleep 1
    done
    return 1
}
obraz_test() { # obraz_test [scsi] — scsi: disk virtio-scsi-pci + scsi-hd orqali (ESP ham shu diskda)
    local ctrl=${1:-blk} name=obraz
    [ "$ctrl" = scsi ] && name="vps-scsi"
    [ -f /usr/share/qemu-efi-aarch64/QEMU_EFI.fd ] || [ -f /usr/share/AAVMF/AAVMF_CODE.fd ] \
        || { echo "SKIP $name: UEFI firmware yöq"; return 2; }
    local img log1=$LOG_DIR/verify-obraz-1.log log2=$LOG_DIR/verify-obraz-2.log fifo res="" holder
    img=$(mktemp /tmp/zamin-obraz-XXXX.img)
    if ! bash scripts/vps/obraz.sh --hajm 2G "$img" >"$LOG_DIR/verify-obraz-mk.log" 2>&1; then
        echo "FAIL $name: obraz.sh xato ($(tail -1 "$LOG_DIR/verify-obraz-mk.log"))"; rm -f "$img"*; return 1
    fi
    fifo=$(mktemp -u /tmp/zamin-obraz-in-XXXX); mkfifo "$fifo"
    sleep 400 >"$fifo" & holder=$!
    if [ "$ctrl" = scsi ]; then
        log1=$LOG_DIR/verify-vps-scsi-1.log log2=$LOG_DIR/verify-vps-scsi-2.log
    fi
    obraz_boot "$img" "$log1" "$fifo" "$ctrl"
    local fail="FAIL $name (1-yuklaniş)"
    if ! obraz_wait "$log1" 'Choose your language' 120; then res="$fail: til tanlaş ekrani çiqmadi ($(grep -aiE -m1 'panic|yiqildi' "$log1" | tr -d '\r' | cut -c1-200); qarang $log1)"
    elif ! grep -qa 'UEFI: xotira xaritasi' "$log1"; then res="$fail: UEFI (BOOTAA64.EFI) yöli işlamadi"
    elif ! grep -qaE 'GICv3' "$log1"; then res="$fail: GICv3 aniqlanmadi"
    elif [ "$ctrl" = scsi ] && ! grep -qaE 'virtio-scsi: LUN 0, [0-9]+ sektor' "$log1"; then res="$fail: virtio-scsi LUN 0 topilmadi"
    elif [ "$ctrl" = scsi ] && ! grep -qaE '\[disk\] virtio-scsi: [0-9]+ MiB' "$log1"; then res="$fail: tizim diski virtio-scsi emas"
    elif [ "$ctrl" = scsi ] && ! grep -qaE 'uziliş orqali tugadi' "$log1"; then res="$fail: virtio-scsi disk uzilişi sinovi ötmadi"
    elif ! grep -qaE '\[disk\] GPT: .* #2 \(LBA 133120' "$log1"; then res="$fail: GPT dagi Zamin bölimi topilmadi"
    elif ! grep -qaE '\[gpu \] virtio-gpu: [0-9]+x[0-9]+' "$log1"; then res="$fail: grafik ekran (virtio-gpu-pci) işlamadi"
    elif ! obraz_wait "$log1" '\[net \] DHCP: IP 10\.0\.2\.15' 30; then res="$fail: DHCP (virtio-net-pci) işlamadi"
    else
        printf '3\r' >"$fifo"
        if ! obraz_wait "$log1" 'full name' 30; then res="$fail: sozlaş ustasi ('3' qabul qilinmadi)"
        else
            printf 'Test User\r' >"$fifo"; obraz_wait "$log1" 'sername|Login:' 30
            printf 'test\r' >"$fifo"; obraz_wait "$log1" 'Password:' 30
            printf 'pass1234\r' >"$fifo"; obraz_wait "$log1" 'epeat' 30
            printf 'pass1234\r' >"$fifo"
            sleep 2
            # sozlamalar diskka yozilgunça (bölim boşida ZAMINDSK) kutamiz
            local k
            for k in $(seq 1 60); do
                python3 - "$img" <<'PY' && break
import sys
f = open(sys.argv[1], "rb"); f.seek(133120 * 512)
sys.exit(0 if f.read(8) == b"ZAMINDSK" else 1)
PY
                sleep 1
            done
        fi
    fi
    kill $QPID 2>/dev/null; wait $QPID 2>/dev/null
    if [ -z "$res" ]; then
        if ! python3 - "$img" >"$LOG_DIR/verify-obraz-gpt.log" 2>&1 <<'PY'
import struct, sys, zlib
f = open(sys.argv[1], "rb"); d = lambda lba, n=1: (f.seek(lba * 512), f.read(512 * n))[1]
mbr = d(0); assert mbr[450] == 0xEE and mbr[510:] == b"\x55\xaa", "himoya MBR buzilgan"
total = f.seek(0, 2) // 512
for lba in (1, total - 1):
    h = d(lba); assert h[:8] == b"EFI PART", f"GPT sarlavhasi (LBA {lba}) buzilgan"
    hc = bytearray(h[:92]); hc[16:20] = bytes(4)
    assert zlib.crc32(hc) == struct.unpack_from("<I", h, 16)[0], f"GPT CRC (LBA {lba}) xato"
    el = struct.unpack_from("<Q", h, 72)[0]
    assert zlib.crc32(d(el, 32)) == struct.unpack_from("<I", h, 88)[0], "bölimlar jadvali buzilgan"
assert d(2048)[82:90] == b"FAT32   ", "ESP (FAT32) buzilgan"
assert d(133120)[:8] == b"ZAMINDSK", "sozlamalar Zamin bölimiga yozilmadi"
print("ok")
PY
        then res="FAIL $name: obraz tuzilmasi: $(tail -1 "$LOG_DIR/verify-obraz-gpt.log")"
        else
            obraz_boot "$img" "$log2" "$fifo" "$ctrl"
            if ! obraz_wait "$log2" '\[conf\] settings loaded from disk \(account: test\)' 120; then
                res="FAIL $name (2-yuklaniş): sozlamalar Zamin bölimidan öqilmadi (qarang $log2)"
            else
                res="OK $name: GPT (ESP + Zamin bölimi$([ "$ctrl" = scsi ] && echo ", virtio-scsi-pci + scsi-hd: $(grep -aoE -m1 'LUN 0, [0-9]+ sektor' "$log1")")) → UEFI → GICv3, virtio-pci: grafika, DHCP, sozlaş → bölimga yozildi (MBR/GPT/ESP butun) → qayta yuklanişda öqildi"
            fi
            kill $QPID 2>/dev/null; wait $QPID 2>/dev/null
        fi
    fi
    kill $holder 2>/dev/null; wait $holder 2>/dev/null
    rm -f "$img" "$img.vars" "$img.sha256" "$fifo"
    echo "$res"
    [[ "$res" == OK* ]]
}
# --- DTB yöli + virtio-pci: -kernel, GICv2 va GICv3, faqat PCI qurilmalar (ECAM DTB dagi
#     pci-host-ecam-generic dan, uzilişlar INTx/interrupt-map orqali) ---
pci_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel
    local g sys log res
    for g in 2 3; do
        sys=$(mktemp /tmp/zamin-pci-XXXX.img); truncate -s 128M "$sys"
        log=$LOG_DIR/verify-pci-gic$g.log; : >"$log"
        timeout 100 qemu-system-aarch64 -machine virt,gic-version=$g -cpu max -m 512M -smp 4 -nographic \
            -kernel "$kernel" -drive "file=$sys,if=none,format=raw,id=d" -device virtio-blk-pci,drive=d \
            -device virtio-rng-pci -nic user,model=virtio-net-pci \
            -device virtio-gpu-pci -device virtio-keyboard-pci -device virtio-tablet-pci </dev/null >"$log" 2>&1 &
        local qpid=$!
        res="FAIL pci (GICv$g): timeout (qarang $log)"
        for _ in $(seq 1 90); do
            sleep 1
            if grep -qaiE 'panic|yiqildi' "$log"; then
                res="FAIL pci (GICv$g): $(grep -aiE -m2 'panic|yiqildi' "$log" | tr -d '\r' | tr '\n' ' ' | cut -c1-300)"; break
            fi
            if grep -qaE 'Choose your language' "$log"; then
                if ! grep -qaE 'PCIe: virtio-pci qurilmalari: .*blk' "$log"; then res="FAIL pci (GICv$g): ECAM sanaş (DTB) işlamadi"
                elif ! grep -qaE '\[disk\] virtio-blk' "$log"; then res="FAIL pci (GICv$g): virtio-blk-pci topilmadi"
                elif ! grep -qaE 'uziliş orqali tugadi' "$log"; then res="FAIL pci (GICv$g): INTx disk uzilişi ötmadi"
                elif ! grep -qaE '\[net \] virtio-net' "$log"; then res="FAIL pci (GICv$g): virtio-net-pci topilmadi"
                elif ! grep -qaE '\[gpu \] virtio-gpu' "$log"; then res="FAIL pci (GICv$g): virtio-gpu-pci topilmadi"
                elif ! grep -qaE 'kiriş: 2 ta virtio-input' "$log"; then res="FAIL pci (GICv$g): virtio-input-pci topilmadi"
                elif ! grep -qaE 'manbalar: virtio-rng' "$log"; then res="FAIL pci (GICv$g): virtio-rng-pci topilmadi"
                else res="OK"; fi
                break
            fi
            kill -0 $qpid 2>/dev/null || { res="FAIL pci (GICv$g): qemu erta çiqdi"; break; }
        done
        kill $qpid 2>/dev/null; wait $qpid 2>/dev/null; rm -f "$sys"
        [ "$res" = OK ] || { echo "$res"; return 1; }
    done
    echo "OK pci: -kernel + DTB ECAM, GICv2 va GICv3 — virtio-pci (blk+INTx, net, gpu, input, rng)"
}
# --- Statik IPv4: Sozlamalar → Tarmoq (GUI) → disk → qayta yuklaniş ---
net_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel
    local d=$LOG_DIR/tarmoq; mkdir -p "$d" /tmp/claude-0; rm -f "$d"/*.png "$d"/*.log
    local form="@settings;w,2;@set_tab3;w,1;@net_manual;bs,20;t,10.0.2.15/24;kp,tab;bs,20;kp,tab;bs,20;t,10.0.2.2;kp,tab;bs,20;t,10.0.2.3;kp,tab;bs,45;t,fec0::10/64;kp,tab;bs,45;t,fe80::2;@net_apply;w,4;m,@park"
    CLICKS="w,2;$form" timeout 300 python3 scripts/agent/shot.py "$kernel" "$d/qollash.png" fresh >"$d/shot1.log" 2>&1
    local l1=$d/qollash.png.log
    [ -s "$d/qollash.png" ] || { echo "FAIL tarmoq: surat olinmadi (qarang $d/shot1.log)"; return 1; }
    grep -qaiE 'panic|yiqildi' "$l1" && { echo "FAIL tarmoq: $(grep -aiE -m1 'panic|yiqildi' "$l1" | cut -c1-200)"; return 1; }
    grep -qaE '\[net \] tarmoq: statik 10\.0\.2\.15/24.*Sozlamalardan' "$l1" || { echo "FAIL tarmoq: 'Qöllaş' statik manzilni qöllamadi (qarang $l1)"; return 1; }
    python3 - /tmp/claude-0/shot-disk.img <<'PY' || { echo "FAIL tarmoq: sozlama diskka yozilmadi"; return 1; }
import sys
t = open(sys.argv[1], "rb").read(17 * 512)[512:].split(b"\0")[0].decode()
need = ["tarmoq=statik", "tarmoq_ip=10.0.2.15", "tarmoq_niqob=255.255.255.0", "tarmoq_shlyuz=10.0.2.2", "tarmoq_dns=10.0.2.3",
        "tarmoq6=statik", "tarmoq6_ip=fec0::10/64", "tarmoq6_shlyuz=fe80::2"]
sys.exit(0 if all(n in t.splitlines() for n in need) else 1)
PY
    # 2-yuklaniş: şu disk bilan (GUI kirişi + Tarmoq bölimi surati)
    CLICKS="t,pass1234;kp,ret;w,4;@settings;w,2;@set_tab3;w,2;m,@park" timeout 300 python3 scripts/agent/shot.py "$kernel" "$d/qayta.png" >"$d/shot2.log" 2>&1
    local l2=$d/qayta.png.log
    [ -s "$d/qayta.png" ] || { echo "FAIL tarmoq: 2-yuklaniş surati olinmadi (qarang $d/shot2.log)"; return 1; }
    grep -qaiE 'panic|yiqildi' "$l2" && { echo "FAIL tarmoq (2): $(grep -aiE -m1 'panic|yiqildi' "$l2" | cut -c1-200)"; return 1; }
    grep -qaE '\[net \] tarmoq: statik 10\.0\.2\.15/24, şlyuz 10\.0\.2\.2, DNS 10\.0\.2\.3 \(diskdagi' "$l2" || { echo "FAIL tarmoq: qayta yuklanişda statik manzil qöllanmadi (qarang $l2)"; return 1; }
    grep -qaE '\[net \] DHCP' "$l2" && { echo "FAIL tarmoq: statik rejimda DHCP sörovi yuborildi"; return 1; }
    grep -qaE 'tarmoq: ping 10\.0\.2\.2 — javob [0-9]+ ms' "$l2" || { echo "FAIL tarmoq: şlyuzga ping ötmadi"; return 1; }
    # statik IPv6 (Netcup kabi: manzil/64 + şlyuz fe80::…) — diskdan qöllanadi, şlyuzga ICMPv6 ping
    grep -qaE '\[net \] IPv6: statik fec0::10/64, şlyuz fe80::2' "$l1" || { echo "FAIL tarmoq: statik IPv6 Sozlamalardan qöllanmadi (qarang $l1)"; return 1; }
    grep -qaE '\[net \] IPv6: statik fec0::10/64, şlyuz fe80::2' "$l2" || { echo "FAIL tarmoq: qayta yuklanişda statik IPv6 qöllanmadi (qarang $l2)"; return 1; }
    grep -qaE 'IPv6: ping fe80::2 — javob [0-9]+ ms' "$l2" || { echo "FAIL tarmoq: IPv6 şlyuzga (fe80::2) ping ötmadi"; return 1; }
    grep -qaE 'tarmoq: DNS zamin\.app → [0-9.]+' "$l2" || echo "  (ogohlantiriş: DNS javobi yöq — xostda internet yöqmi?)"
    cp "$d/qollash.png" docs/settings-network.png
    echo "OK tarmoq: GUI → statik 10.0.2.15/24 + IPv6 fec0::10/64 (şlyuz fe80::2) → diskka → qayta yuklanişda DHCP siz qöllandi, ping şlyuz (IPv4 va IPv6)$(grep -qaE 'tarmoq: DNS zamin' "$l2" && echo ' + DNS')"
}
# --- Zamin paneli (tezkor sozlamalar): karnay belgisi → slayder 30% → Sozlamalar → Övoz da ham 30%,
#     diskka saqlanadi (qayta yuklanişda 30%), klaviatura (Alt+Q, Tab, ←) bilan 20%, panel burçaklari toza ---
panel_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel
    local d=$LOG_DIR/panel; mkdir -p "$d" /tmp/claude-0; rm -f "$d"/*.png "$d"/*.log "$d"/*.txt
    # özbekça (SETUP_LANG=1): panel matnlari yangi alifboda — docs/panel-tezkor.png
    SETUP_LANG=1 CLICKS="w,2;@spk;w,1;@qvol30;m,@park;w,1;snap,panel;kp,esc;w,1;@settings;w,2;@set_tab2;w,1;m,@park" \
        timeout 300 python3 scripts/agent/shot.py "$kernel" "$d/sozlama.png" fresh >"$d/shot1.log" 2>&1
    local l1=$d/sozlama.png.log
    [ -s "$d/sozlama.png" ] && [ -s "$d/sozlama_panel.png" ] || { echo "FAIL panel: surat olinmadi (qarang $d/shot1.log)"; return 1; }
    grep -qaiE 'panic|yiqildi' "$l1" && { echo "FAIL panel: $(grep -aiE -m1 'panic|yiqildi' "$l1" | cut -c1-200)"; return 1; }
    grep -qaE '\[panel\] övoz balandligi: 30%' "$l1" || { echo "FAIL panel: slayder 30% ga surilmadi (qarang $l1)"; return 1; }
    python3 scripts/agent/check_corners.py --quick "$d/sozlama_panel.png" >"$d/burchak.txt" 2>&1 || {
        echo "FAIL panel: burçak/qirrada to'q piksel: $(grep -m2 NUQSON "$d/burchak.txt" | tr '\n' ' ')"; return 1; }
    python3 scripts/agent/panel_vol.py "$d/sozlama.png" 30 >"$d/vol1.txt" 2>&1 || { echo "FAIL panel: Sozlamalar → Övoz 30% emas: $(cat "$d/vol1.txt")"; return 1; }
    grep -qa "^ovoz=30" <(head -c 8704 /tmp/claude-0/shot-disk.img | tail -c 8192 | tr '\0' '\n') || { echo "FAIL panel: övoz diskka saqlanmadi"; return 1; }
    # 2-yuklaniş: şu disk — 30% tiklanadi; Alt+Q → Tab (slayder) → ← ← (20%) → Esc
    CLICKS="t,pass1234;kp,ret;w,4;@settings;w,2;@set_tab2;w,1;m,@park;snap,qayta;kd,alt;kp,q;ku,alt;kp,tab;kp,left;kp,left;w,1;snap,klav;kp,esc;w,1" \
        timeout 300 python3 scripts/agent/shot.py "$kernel" "$d/klav.png" >"$d/shot2.log" 2>&1
    local l2=$d/klav.png.log
    [ -s "$d/klav.png" ] && [ -s "$d/klav_qayta.png" ] || { echo "FAIL panel: 2-yuklaniş surati olinmadi (qarang $d/shot2.log)"; return 1; }
    grep -qaiE 'panic|yiqildi' "$l2" && { echo "FAIL panel (2): $(grep -aiE -m1 'panic|yiqildi' "$l2" | cut -c1-200)"; return 1; }
    python3 scripts/agent/panel_vol.py "$d/klav_qayta.png" 30 >"$d/vol2.txt" 2>&1 || { echo "FAIL panel: qayta yuklanişda övoz 30% emas: $(cat "$d/vol2.txt")"; return 1; }
    python3 scripts/agent/panel_vol.py "$d/klav.png" 20 >"$d/vol3.txt" 2>&1 || { echo "FAIL panel: klaviatura (←) bilan 20% bölmadi: $(cat "$d/vol3.txt")"; return 1; }
    python3 scripts/agent/check_corners.py --quick "$d/klav_klav.png" >"$d/burchak2.txt" 2>&1 || {
        echo "FAIL panel: klaviatura suratida burçak nuqsoni: $(grep -m2 NUQSON "$d/burchak2.txt" | tr '\n' ' ')"; return 1; }
    grep -qa "^ovoz=20" <(head -c 8704 /tmp/claude-0/shot-disk.img | tail -c 8192 | tr '\0' '\n') || { echo "FAIL panel: klaviatura bilan özgargan övoz diskka saqlanmadi"; return 1; }
    cp "$d/sozlama_panel.png" docs/panel-tezkor.png
    echo "OK panel: karnay → slayder 30% → Sozlamalar → Övoz 30% → diskka → qayta yuklanişda 30%, Alt+Q/Tab/← → 20%, burçaklar toza"
}
if [ "$MODE" = "panel" ]; then
    panel_test; exit $?
fi
# --- Mahalliy sayt (GUI): terminalda `xizmat qosh sayt veb 8080 /dasturlar` → terminal yopiladi →
#     brauzer http://127.0.0.1:8080/ (loopback → veb xizmati) — papka röyxati havolalari körinadi ---
mahalliy_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel
    local d=$LOG_DIR/mahalliy n; mkdir -p "$d" /tmp/claude-0; rm -f "$d"/*.png "$d"/*.log
    SETUP_LANG=1 CLICKS="w,2;@terminal;w,3;t,xizmat qosh sayt veb 8080 /dasturlar;kp,ret;w,2;186,85;w,2;@browser;w,4;258,123;w,1;u,http://127.0.0.1:8080/;w,4;m,@park;w,1" \
        timeout 300 python3 scripts/agent/shot.py "$kernel" "$d/sayt.png" fresh >"$d/shot.log" 2>&1
    [ -s "$d/sayt.png" ] || { echo "FAIL mahalliy: surat olinmadi (qarang $d/shot.log)"; return 1; }
    grep -qaiE 'panic|yiqildi' "$d/sayt.png.log" && { echo "FAIL mahalliy: $(grep -aiE -m1 'panic|yiqildi' "$d/sayt.png.log" | cut -c1-200)"; return 1; }
    grep -qa '\[xizm\] sayt: işga tuşdi' "$d/sayt.png.log" || { echo "FAIL mahalliy: xizmat işga tuşmadi (qarang $d/sayt.png.log)"; return 1; }
    # havola rangi (#5aa9ff atrofida) — papka röyxati brauzerda çizildi
    n=$(python3 -c "
from PIL import Image
im = Image.open('$d/sayt.png').convert('RGB')
print(sum(1 for x in range(20, 200) for y in range(230, 690)
          if abs(im.getpixel((x, y))[0] - 90) < 30 and abs(im.getpixel((x, y))[1] - 169) < 30 and abs(im.getpixel((x, y))[2] - 255) < 30))")
    [ "$n" -ge 150 ] || { echo "FAIL mahalliy: brauzerda papka röyxati körinmadi (havola pikseli $n < 150)"; return 1; }
    cp "$d/sayt.png" docs/web-mahalliy.png
    echo "OK mahalliy: xizmat (veb 8080) → brauzer http://127.0.0.1:8080/ (loopback) — papka röyxati çizildi ($n havola pikseli)"
}
if [ "$MODE" = "mahalliy" ]; then
    mahalliy_test; exit $?
fi
# --- IPv6: QEMU -netdev user,ipv4=on,ipv6=on — SLAAC (RA, fec0::/64), ping fec0::2, IPv4 ham ---
ipv6_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel res
    res=$(timeout 300 python3 scripts/agent/ipv6_sinov.py "$kernel" "$LOG_DIR/verify-ipv6.log" 2>&1)
    echo "${res:-FAIL ipv6: timeout (qarang $LOG_DIR/verify-ipv6.log)}"
    [[ "$res" == OK* ]]
}
if [ "$MODE" = "ipv6" ]; then
    ipv6_test; exit $?
fi
if [ "$MODE" = "tarmoq" ]; then
    net_test; exit $?
fi
# --- Sozlamalar → Sana va vaqt: mintaqa ‹ › , NTP server maydoni, NTP almaştirgiç → disk ---
vaqt_test() {
    local kernel=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel
    local d=$LOG_DIR/vaqt; mkdir -p "$d" /tmp/claude-0; rm -f "$d"/*.png "$d"/*.log
    # Soxta SNTP server (xostda UDP/123; mehmon uni 10.0.2.2 da köradi) — 2030-01-01 00:00:00 UTC
    python3 scripts/agent/fake_ntp.py 123 1893456000 "$d/ntp-server.log" >"$d/ntp-server.err" 2>&1 &
    local ntpd=$!
    sleep 0.5
    kill -0 $ntpd 2>/dev/null || { echo "FAIL vaqt: soxta NTP server UDP/123 ni oça olmadi ($(tail -1 "$d/ntp-server.err"))"; return 1; }
    # VPS yöli (UEFI + ACPI, PL031 yöq — Netcup kabi): mintaqa Toşkent (+5) → › Dehli → › Katmandu → ‹ Dehli;
    # server maydoniga 10.0.2.2 (Enter — saqlaş va darhol sinxronlaş); NTP öçirib-yoqiş
    local f="@settings;w,2;@set_tab6;w,1;@time_tz_next;w,1;@time_tz_next;w,1;@time_tz_prev;w,1;@time_field;bs,30;t,10.0.2.2;kp,ret;w,1;@time_auto;w,1;@time_auto;w,12;m,@park"
    CLICKS="w,8;$f" timeout 300 python3 scripts/agent/shot.py "$kernel" "$d/vaqt.png" fresh --vps >"$d/shot.log" 2>&1
    kill $ntpd 2>/dev/null; wait $ntpd 2>/dev/null
    local l=$d/vaqt.png.log
    [ -s "$d/vaqt.png" ] || { echo "FAIL vaqt: surat olinmadi (qarang $d/shot.log)"; return 1; }
    grep -qaiE 'panic|yiqildi' "$l" && { echo "FAIL vaqt: $(grep -aiE -m1 'panic|yiqildi' "$l" | cut -c1-200)"; return 1; }
    grep -qaE "\[ok\] SNTP: .*\([0-9]+ sinov\)" "$l" || { echo "FAIL vaqt: SNTP self-test yöq"; return 1; }
    grep -qa 'Vaqt manbai: UEFI' "$l" || { echo "FAIL vaqt: VPS yölida boşlang'iç manba UEFI emas"; return 1; }
    # standart server (pool.ntp.org) — internetsiz muhitda osilmasdan "javob bermadi" bilan tugaydi
    grep -qaE '\[ntp \] (NTP server javob bermadi \(pool\.ntp\.org\)|vaqt sinxronlandi)' "$l" || { echo "FAIL vaqt: NTP oqimi standart server bilan natija yozmadi (osilib qoldimi?)"; return 1; }
    grep -qaE '\[ntp \] vaqt sinxronlandi: 2030-01-01 00:00:0[0-2] UTC \(stratum 2\)' "$l" || { echo "FAIL vaqt: 10.0.2.2 dagi NTP server bilan sinxronlanmadi (qarang $l)"; return 1; }
    [ -s "$d/ntp-server.log" ] || { echo "FAIL vaqt: NTP serverga sörov kelmadi"; return 1; }
    python3 - /tmp/claude-0/shot-disk.img <<'PY' || { echo "FAIL vaqt: sozlama diskka yozilmadi (mintaqa=330, ntp=ha, ntp_server=10.0.2.2 kutilgan)"; return 1; }
import sys
t = open(sys.argv[1], "rb").read(17 * 512)[512:].split(b"\0")[0].decode()
need = ["mintaqa=330", "ntp=ha", "ntp_server=10.0.2.2"]
sys.exit(0 if all(n in t.splitlines() for n in need) else 1)
PY
    cp "$d/vaqt.png" docs/settings-time.png
    echo "OK vaqt: SNTP self-test; VPS (UEFI, PL031 yöq): pool.ntp.org — internetsiz jim tugadi, Sozlamalar → Sana va vaqt: server 10.0.2.2 → NTP 2030-01-01 00:00 UTC (stratum 2), mintaqa ›,›,‹ → UTC+5:30, NTP öçir/yoq → diskka"
}
if [ "$MODE" = "vaqt" ]; then
    vaqt_test; exit $?
fi
if [ "$MODE" = "pci" ]; then
    pci_test; exit $?
fi
if [ "$MODE" = "obraz" ]; then
    obraz_test; rc=$?; [ $rc -eq 2 ] && exit 0; exit $rc
fi
if [ "$MODE" = "vps" ]; then
    vps_all; rc=$?; [ $rc -eq 2 ] && exit 0; exit $rc
fi

# --- Yuklaniş sinovi: toza disk, faqat seriya port ---
KERNEL=${CARGO_TARGET_DIR:-target}/aarch64-unknown-none-softfloat/debug/kernel
DISK=$(mktemp /tmp/zamin-verify-XXXX.img); truncate -s 128M "$DISK"
BOOT_LOG="$LOG_DIR/verify-boot.log"; : >"$BOOT_LOG"
timeout 150 qemu-system-aarch64 -machine virt -cpu max -m 512M -smp 4 -nographic \
    -drive "file=$DISK,if=none,format=raw,id=d" -device virtio-blk-device,drive=d \
    -device virtio-rng-device -kernel "$KERNEL" </dev/null >"$BOOT_LOG" 2>&1 &
QPID=$!
RESULT="FAIL boot: timeout (setup prompt never appeared)"
for _ in $(seq 1 140); do
    sleep 1
    if grep -qaiE 'panic|yiqildi' "$BOOT_LOG"; then
        RESULT="FAIL boot: $(grep -aiE -m2 'panic|yiqildi' "$BOOT_LOG" | tr -d '\r' | tr '\n' ' ' | cut -c1-300)"; break
    fi
    if grep -qaE 'Choose your language|Tilni tanlang|Выберите язык' "$BOOT_LOG"; then
        OKS=$(grep -acE '\[ok\]|\] .* OK$|— OK' "$BOOT_LOG")
        RESULT="OK build+boot (0 warnings, self-test lines: $OKS)"; break
    fi
    kill -0 $QPID 2>/dev/null || { RESULT="FAIL boot: qemu exited early"; break; }
done
kill $QPID 2>/dev/null; wait $QPID 2>/dev/null; rm -f "$DISK"
echo "$RESULT"
[[ "$RESULT" == OK* ]] || exit 1

# --- Seriya qobiq: terminal fayl buyruqlari (nusxa, köçir, qidir, bosh, oxir, hajm) ---
QRES=$(timeout 300 python3 scripts/agent/seriya_qobiq.py "$KERNEL" "$LOG_DIR/verify-qobiq.log" 2>&1)
echo "${QRES:-FAIL seriya qobiq: timeout (qarang $LOG_DIR/verify-qobiq.log)}"
[[ "$QRES" == OK* ]] || exit 1

# --- Veb server: TCP tinglaş/qabul qiliş + `veb` (GET/HEAD, MIME, 301/403/404/405, katta fayl
#     bayt-bayt) — QEMU hostfwd orqali xostdan HTTP sörovlar (seriya_veb.py) ---
WRES=$(timeout 300 python3 scripts/agent/seriya_veb.py "$KERNEL" "$LOG_DIR/verify-veb.log" 2>&1)
echo "${WRES:-FAIL seriya veb: timeout (qarang $LOG_DIR/verify-veb.log)}"
[[ "$WRES" == OK* ]] || exit 1

# --- Grafik terminal: ANSI SGR ranglari (`ls /` — kök qalin papkalar, `rang` — 16 rangli jadval,
#     xato — qizil). shot.py PIXCHECK terminal oynasi içidagi rangli piksellarni sanaydi. ---
mkdir -p /tmp/claude-0
TRES=$(SETUP_LANG=1 PIXCHECK="ls:63a8ff:200;:ff8a94:100;:e0aaff:100;:4fd6d6:300;:f0616d:200" \
    CLICKS="w,2;@terminal;w,3;t,ls /;kp,ret;w,2;snap,ls;t,rang;kp,ret;w,2;t,cat yoq;kp,ret;w,2;m,@park" \
    timeout 300 python3 scripts/agent/shot.py "$KERNEL" "$LOG_DIR/terminal-rang.png" fresh 2>&1)
if ! echo "$TRES" | grep -q "pixcheck yakuniy #f0616d" || echo "$TRES" | grep -q "PIXCHECK FAIL"; then
    echo "FAIL terminal ranglari: $(echo "$TRES" | grep -E 'pixcheck|FAIL' | tr '\n' ' ' | cut -c1-300)"; exit 1
fi
echo "[ok] terminal ranglari: $(echo "$TRES" | grep -c '^pixcheck') piksel tekşiruvi (ls /, rang, xato) ötdi"

# --- Yumaloq burçaklar regressiyasi: brauzer sahifalari suratga olinadi va
#     check_corners.py dan ötkaziladi ("qora tişçalar" qaytmasligi uçun) ---
#   Ekran ölçamlari: 1280x800 (QEMU standarti), 1024x768, 1920x1080 (Netcup VNC) — virtio-gpu
#   xres/yres (yadro GET_DISPLAY_INFO orqali oladi), hamda VPS yöli: UEFI + ACPI + GICv3 +
#   virtio-gpu-pci (1920x1080). Koordinatalar ("@browser", "@max", ...) zgeom.py dan.
CDIR="$LOG_DIR/corners"; mkdir -p "$CDIR" /tmp/claude-0; rm -f "$CDIR"/*.png "$CDIR"/*.txt
M="m,@park;w,1"
# 1280x800: brauzer (dok) → kattalaştiriş → zamin://matn (boşi, yarim aylantirilgan) → zamin://bezak → zamin://inline → zamin://qatlam → zamin://psevdo → zamin://overflow
CLICKS="@browser;w,2;@max;w,1;u,zamin://matn;$M;snap,matn;m,@center;wd,8;$M;snap,matn2;m,@center;wd,40;$M;snap,matn3;u,zamin://bezak;$M;snap,bezak;m,@center;wd,12;$M;snap,bezak2;u,zamin://inline;$M;snap,inline;u,zamin://qatlam;$M;snap,qatlam;u,zamin://psevdo;$M;snap,psevdo;u,zamin://overflow;$M" \
    timeout 300 python3 scripts/agent/shot.py "$KERNEL" "$CDIR/overflow.png" fresh >"$CDIR/shot.log" 2>&1
# matn3 / bezak2 — sahifalar oxiri: har burçak alohida radius, 50% doira avatar, 0 radius bilan aralaş,
# qalin çegara + katta (80 px) radius, qorong'i fonli blok (T56)
SHOTS=("$CDIR/overflow_matn.png" "$CDIR/overflow_matn2.png" "$CDIR/overflow_matn3.png" "$CDIR/overflow_bezak.png" "$CDIR/overflow_bezak2.png" "$CDIR/overflow_inline.png" "$CDIR/overflow_qatlam.png" "$CDIR/overflow_psevdo.png" "$CDIR/overflow.png")
# boşqa ölçamlar va VPS yöli: zamin://matn (boşi va yarim aylantirilgan)
CM="@browser;w,2;@max;w,1;u,zamin://matn;$M;snap,top;m,@center;wd,8;$M"
VPS_FW=""
for f in /usr/share/qemu-efi-aarch64/QEMU_EFI.fd /usr/share/AAVMF/AAVMF_CODE.fd; do [ -f "$f" ] && { VPS_FW=$f; break; }; done
for cfg in "1024x768" "1920x1080" "1920x1080 --vps"; do
    sz=${cfg%% *}; tag=matn-$sz; [[ "$cfg" == *--vps ]] && { [ -n "$VPS_FW" ] || continue; tag=vps-$sz; }
    # shellcheck disable=SC2086
    CLICKS="$CM" timeout 420 python3 scripts/agent/shot.py "$KERNEL" "$CDIR/$tag.png" fresh --size $cfg >"$CDIR/shot-$tag.log" 2>&1
    SHOTS+=("$CDIR/${tag}_top.png" "$CDIR/$tag.png")
done
for f in "${SHOTS[@]}"; do
    [ -s "$f" ] || { echo "FAIL burçaklar: surat olinmadi ($f, qarang $CDIR/shot*.log)"; exit 1; }
done
# surat ölçami sorovga mos kelişi şart (yadro boşqa ölçamga qaytib ketmasin)
for f in "${SHOTS[@]}"; do
    want=1280x800; [[ "$f" =~ -([0-9]+x[0-9]+) ]] && want=${BASH_REMATCH[1]}
    got=$(python3 -c "from PIL import Image; import sys; print('%dx%d' % Image.open(sys.argv[1]).size)" "$f")
    [ "$got" = "$want" ] || { echo "FAIL burçaklar: $(basename "$f") ölçami $got (kutilgan $want)"; exit 1; }
done
[ -f "$CDIR/vps-1920x1080.png.log" ] && ! grep -qaE "ACPI MADT: GICv3" "$CDIR/vps-1920x1080.png.log" && {
    echo "FAIL burçaklar: VPS surati ACPI + GICv3 yölida olinmadi"; exit 1; }
NBAD=0
for f in "${SHOTS[@]}"; do
    if ! python3 scripts/agent/check_corners.py "$f" >"$f.txt" 2>&1; then
        NBAD=$((NBAD + 1)); echo "  $(basename "$f"): $(grep -m2 -E 'NUQSON|burchaklar' "$f.txt" | tr '\n' ' ')"
    fi
done
[ "$NBAD" -eq 0 ] || { echo "FAIL burçaklar: $NBAD surat nuqsonli (qarang $CDIR)"; exit 1; }
[ -s "$CDIR/matn-1920x1080_top.png" ] && cp "$CDIR/matn-1920x1080_top.png" docs/web-corners-1920.png
[ -s "$CDIR/overflow_inline.png" ] && cp "$CDIR/overflow_inline.png" docs/web-inline.png
[ -s "$CDIR/overflow_qatlam.png" ] && cp "$CDIR/overflow_qatlam.png" docs/web-qatlam.png
[ -s "$CDIR/overflow_psevdo.png" ] && cp "$CDIR/overflow_psevdo.png" docs/web-psevdo.png
# o'z-o'zini sinaş: burçak yaqiniga bitta qora piksel — tekşiruvçi 1 qaytarişi şart (1280 va 1920 suratlarda)
for src in "$CDIR/overflow_bezak.png" "$CDIR/matn-1920x1080_top.png"; do
    [ -s "$src" ] || continue
    python3 - "$src" "$CDIR/selftest.png" <<'PY' || { echo "FAIL burçaklar: o'z-o'zini sinaş surati yasalmadi"; exit 1; }
import subprocess, sys
from PIL import Image
out = subprocess.run([sys.executable, "scripts/agent/check_corners.py", sys.argv[1], "-v"], capture_output=True, text=True).stdout
ln = next(l for l in out.splitlines() if l.startswith("BURCHAK"))
cx, cy, sx, sy = map(int, ln.split()[1:5])
im = Image.open(sys.argv[1]).convert("RGB")
im.putpixel((cx + 2 * sx, cy + 2 * sy), (0, 0, 0))
im.save(sys.argv[2])
PY
    python3 scripts/agent/check_corners.py "$CDIR/selftest.png" >"$CDIR/selftest.txt" 2>&1; st=$?
    [ $st -eq 1 ] || { echo "FAIL burçaklar: qora pikselli surat ($(basename "$src")) tekşiruvdan ötib ketdi (kod $st, check_corners.py buzilgan)"; exit 1; }
done
# o'z-o'zini sinaş (yoy): katta radiusli burçak (50% doira avatar, r >= 20) yoyi örtasiga bitta qora
# piksel — u 6x6 burçak hududidan uzoqda, faqat yoy böylab tekşiruv (arc_corner) uni topadi
python3 - "$CDIR/overflow_bezak2.png" "$CDIR/selftest-yoy.png" <<'PY' || { echo "FAIL burçaklar: yoy o'z-o'zini sinaş surati yasalmadi (katta radiusli burçak topilmadi)"; exit 1; }
import subprocess, sys
from PIL import Image
out = subprocess.run([sys.executable, "scripts/agent/check_corners.py", sys.argv[1], "-v"], capture_output=True, text=True).stdout
ln = next(l for l in out.splitlines() if l.startswith("YOY") and min(map(int, l.split()[3:5])) >= 20)
x, y = map(int, ln.split()[1:3])
im = Image.open(sys.argv[1]).convert("RGB")
im.putpixel((x, y), (0, 0, 0))
im.save(sys.argv[2])
PY
python3 scripts/agent/check_corners.py "$CDIR/selftest-yoy.png" >"$CDIR/selftest-yoy.txt" 2>&1; st=$?
{ [ $st -eq 1 ] && grep -q "NUQSON (yoy)" "$CDIR/selftest-yoy.txt"; } || { echo "FAIL burçaklar: yoyga qöyilgan qora piksel topilmadi (kod $st, arc_corner buzilgan)"; exit 1; }
[ -s "$CDIR/overflow_bezak2.png" ] && cp "$CDIR/overflow_bezak2.png" docs/web-radius.png
[ -s "$CDIR/overflow_matn3.png" ] && cp "$CDIR/overflow_matn3.png" docs/web-radius-matn.png
echo "[ok] burchaklar: ${#SHOTS[@]} surat toza (1280x800, 1024x768, 1920x1080$([ -n "$VPS_FW" ] && echo ", VPS UEFI+ACPI+GICv3 1920x1080"))"

# --- Yumaloq burçaklar: qorong'i holat (T49). Zamin paneli orqali mavzu rangi almaştiriladi,
#     keyin zamin://matn va zamin://bezak qorong'i sahifa fonida (?fon=111 → body{background:#111},
#     gui.rs luma<128 yöli) va taqqoslaş uçun och fonda (?fon=fff, zamin://bezak) suratga olinadi.
#     check_corners.py --strict: burçakdagi 3x3 piksel sahifa foni va blok rangidan to'q emas,
#     yumaloq burçakning çetki pikseli taşqi fondan 8 birlikdan köp farq qilmaydi ---
DDIR="$LOG_DIR/corners-dark"; mkdir -p "$DDIR"; rm -f "$DDIR"/*.png "$DDIR"/*.txt
CLICKS="w,2;@spk;w,1;@qacc4;w,1;snap,panel;kp,esc;w,1;@browser;w,2;@max;w,1;u,zamin://matn?fon=111;$M;snap,qmatn;m,@center;wd,26;$M;snap,qmatn2;u,zamin://bezak?fon=111;$M;snap,qbezak;m,@center;wd,12;$M;snap,qbezak2;w,2;u,zamin://matn?fon=fff;m,@center;wd,26;$M;snap,omatn2;u,zamin://bezak;$M" \
    timeout 400 python3 scripts/agent/shot.py "$KERNEL" "$DDIR/obezak.png" fresh >"$DDIR/shot.log" 2>&1
DSHOTS=("$DDIR/obezak_qmatn.png:qorong'i" "$DDIR/obezak_qmatn2.png:qorong'i" "$DDIR/obezak_qbezak.png:qorong'i" "$DDIR/obezak_qbezak2.png:qorong'i"
        "$DDIR/obezak_omatn2.png:och" "$DDIR/obezak.png:och")
NBAD=0; NDARK=0
for e in "${DSHOTS[@]}"; do
    f=${e%%:*}; kind=${e##*:}
    [ -s "$f" ] || { echo "FAIL burçaklar (qorong'i): surat olinmadi ($f, qarang $DDIR/shot.log)"; exit 1; }
    if ! python3 scripts/agent/check_corners.py --strict "$f" >"$f.txt" 2>&1; then
        NBAD=$((NBAD + 1)); echo "  $(basename "$f") [$kind]: $(grep -m2 -E 'NUQSON|burchaklar' "$f.txt" | tr '\n' ' ')"
    fi
    # sahifa foni (check_corners.py: sahifa çap çetidagi eng köp rang) va qat'iy tekşirilgan burçaklar
    if [ "$kind" = "qorong'i" ]; then
        grep -q "^fon #111111," "$f.txt" || { echo "FAIL burçaklar (qorong'i): $(basename "$f") sahifa foni #111 emas ($(grep -m1 '^fon' "$f.txt"))"; exit 1; }
        NDARK=$((NDARK + 1))
    fi
    grep -qE "qat'iy: [1-9]" "$f.txt" || { echo "FAIL burçaklar (qorong'i): $(basename "$f") — birorta burçak qat'iy tekşirilmadi"; exit 1; }
done
[ "$NBAD" -eq 0 ] || { echo "FAIL burçaklar (qorong'i): $NBAD surat nuqsonli (qarang $DDIR)"; exit 1; }
# mavzu rangi haqiqatan almaştirilgan (panel surati: 5-namuna tanlangan, oq halqa)
python3 - "$DDIR/obezak_panel.png" <<'PY' || { echo "FAIL burçaklar (qorong'i): Zamin panelida mavzu rangi tanlanmadi"; exit 1; }
import sys; sys.path.insert(0, "scripts/agent")
import zgeom
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB"); g = zgeom.metrics(*im.size)
x, y = g["qacc4"]; r = g["u"] * 5 // 8
ring = [im.getpixel((x + dx, y)) for dx in range(r - 3, r + 1)] + [im.getpixel((x - dx, y)) for dx in range(r - 3, r + 1)]
sys.exit(0 if any(min(p) > 200 for p in ring) else 1)
PY
# o'z-o'zini sinaş: qorong'i suratdagi yumaloq burçakning çetki pikseli yarim aralaştiriladi —
# qat'iy tekşiruv 1 qaytarişi şart
python3 - "$DDIR/obezak_qbezak.png" "$DDIR/selftest.png" <<'PY' || { echo "FAIL burçaklar (qorong'i): o'z-o'zini sinaş surati yasalmadi"; exit 1; }
import subprocess, sys
from PIL import Image
out = subprocess.run([sys.executable, "scripts/agent/check_corners.py", sys.argv[1], "-v"], capture_output=True, text=True).stdout
ln = next(l for l in out.splitlines() if l.startswith("BURCHAK"))
cx, cy, sx, sy = map(int, ln.split()[1:5])
im = Image.open(sys.argv[1]).convert("RGB")
a, b = im.getpixel((cx, cy)), im.getpixel((cx + 8 * sx, cy + 8 * sy))
im.putpixel((cx, cy), tuple((p + q) // 2 for p, q in zip(a, b)))
im.save(sys.argv[2])
PY
python3 scripts/agent/check_corners.py --strict "$DDIR/selftest.png" >"$DDIR/selftest.txt" 2>&1; st=$?
[ $st -eq 1 ] || { echo "FAIL burçaklar (qorong'i): yarim aralaşgan burçak pikseli tekşiruvdan ötib ketdi (kod $st)"; exit 1; }
cp "$DDIR/obezak_qmatn2.png" docs/corners-dark.png
cp "$DDIR/obezak_omatn2.png" docs/corners-light.png
echo "[ok] burchaklar (qorong'i): $NDARK qorong'i (#111, panel orqali mavzu rangi) + $((${#DSHOTS[@]} - NDARK)) och surat, qat'iy tekşiruv toza"

# --- Yumaloq burçaklar: UEFI GOP zaxira ekrani (ramfb, virtio-gpu yöq): 1280x800 (fw_cfg, qadam
#     1344, RGBX) va 1024x768 (EDK2 ramfb, BGRX, -cpu neoverse-n1); firmware bölmasa — SKIP ---
GDIR="$LOG_DIR/corners-gop"
python3 scripts/agent/check_corners.py --gop "$KERNEL" "$GDIR" >"$GDIR.txt" 2>&1; rc=$?
tail -1 "$GDIR.txt"
[ $rc -eq 0 ] || { grep -m3 -E "NUQSON|FAIL" "$GDIR.txt"; exit 1; }
[ -s "$GDIR/gop-1280x800_bezak.png" ] && cp "$GDIR/gop-1280x800_bezak.png" docs/web-corners-gop.png

# --- Zamin paneli (tezkor sozlamalar) ---
panel_test || exit 1

# --- Mahalliy sayt: xizmat + loopback + brauzer ---
mahalliy_test || exit 1

# --- IPv6: SLAAC + ICMPv6 echo (seriya qobiq) ---
ipv6_test || exit 1

# --- Statik IPv4 + IPv6 (Sozlamalar → Tarmoq) ---
net_test || exit 1

# --- Sana va vaqt: SNTP, vaqt mintaqasi (Sozlamalar) ---
vaqt_test || exit 1

# --- DTB + virtio-pci (GICv2/GICv3) ---
pci_test || exit 1

# --- VPS (UEFI) yuklaniş ---
vps_all; rc=$?
[ $rc -eq 1 ] && exit 1

# --- Quvvat tugmasi: muloyim öçiriş (ACPI GED / PL061 gpio-keys) ---
power_test || exit 1

# --- VPS disk obrazi (GPT, bitta disk) ---
obraz_test; rc=$?
[ $rc -eq 1 ] && exit 1
exit 0
