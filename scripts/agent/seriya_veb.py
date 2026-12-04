#!/usr/bin/env python3
"""Veb server sinovi: TCP tinglaş/qabul qiliş va `veb` HTTP fayl serveri.

   seriya_veb.py KERNEL LOG

Toza disk bilan QEMU (grafikasiz) işga tuşiriladi, seriya port orqali sozlaş ustasi
(English) ötiladi, terminalda `veb` fonda işga tuşiriladi va xostdan (QEMU hostfwd orqali)
HTTP sörovlar yuborilib, javoblar tekşiriladi.
Çiqiş kodi 0 — ötdi; natija bir qator matn (OK/FAIL) stdout ga.
"""
import os
import re
import subprocess
import sys
import tempfile
import time

kernel, log_path = sys.argv[1], sys.argv[2]
# Xostdagi böş port
import socket
def free_port():
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close()
    return p
HPORT, SPORT = free_port(), free_port()
disk = tempfile.NamedTemporaryFile(prefix="zamin-veb-", suffix=".img", delete=False).name
os.truncate(disk, 128 << 20)
log = open(log_path, "wb")
q = subprocess.Popen(
    ["qemu-system-aarch64", "-machine", "virt", "-cpu", "max", "-m", "512M", "-smp", "2", "-nographic",
     "-drive", f"file={disk},if=none,format=raw,id=d", "-device", "virtio-blk-device,drive=d",
     "-device", "virtio-rng-device", "-kernel", kernel,
     "-nic", f"user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:{HPORT}-:8080,hostfwd=tcp:127.0.0.1:{SPORT}-:8081"],
    stdin=subprocess.PIPE, stdout=log, stderr=subprocess.STDOUT)


# Fon oqimlarining yadro xabarlari (masalan, "[ntp ] ...") istalgan paytda seriya konsolga
# tuşadi — buyruq aksi / çiqişi orasidan olib taşlanadi
KLOG = re.compile(r"\[(ntp |dhcp|net |ipv6|xizm)\] [^\n]*\n")


def text():
    with open(log_path, "rb") as f:
        return KLOG.sub("", f.read().decode("utf-8", "replace"))


def fail(msg):
    q.kill()
    q.wait()
    os.unlink(disk)
    print(f"FAIL seriya veb: {msg} (qarang {log_path})")
    sys.exit(1)


def wait(pattern, timeout=60, since=0):
    end = time.time() + timeout
    while time.time() < end:
        t = text()
        if re.search(r"panic|yiqildi", t, re.I):
            fail("panic: " + re.search(r".*(panic|yiqildi).*", t, re.I).group(0)[:200])
        if re.search(pattern, t[since:]):
            return
        if q.poll() is not None:
            fail("qemu çiqib ketdi")
        time.sleep(0.3)
    fail(f"kutilgan matn çiqmadi: {pattern!r}")


def send(s):
    # Seriya portga belgima-belgi (FIFO tölib ketmasin)
    for ch in s.encode():
        q.stdin.write(bytes([ch]))
        q.stdin.flush()
        time.sleep(0.004)


PROMPT = r"@zamin:[^\n]*> "


def cmd(line, timeout=30):
    """Buyruqni yuboradi va keyingi taklifni kutadi. Natija: buyruq çiqişi (qatorlar)."""
    start = len(text())
    send(line + "\r")
    wait(PROMPT, timeout, since=start + len(line))
    out = text()[start:]
    lines = [l.rstrip("\r") for l in out.replace("\r\n", "\n").split("\n")]
    # buyruq aksi odatda 1-qator, lekin undan oldin fon jurnal qatori kelishi mumkin — aksni izlaymiz
    k = next((i for i, l in enumerate(lines[:-1]) if l.endswith(line)), 0)
    return lines[k + 1:-1]  # oxirgisi — yangi taklif


wait(r"Choose your language", 120)
send("3\r"); wait(r"full name")
send("Test User\r"); wait(r"sername|Login:")
send("test\r"); wait(r"Password:")
send("pass1234\r"); wait(r"epeat")
send("pass1234\r")
wait(PROMPT, 60)


import http.client
cmd("til uz")
checks = []


def check(name, got, want):
    if got != want:
        fail(f"{name}: kutilgan {want!r}, olindi {got!r}")
    checks.append(name)


out = cmd("veb --sinov")
if not out or not re.match(r"veb sinov: (\d+)/\1$", out[-1]):
    fail(f"veb --sinov: {out!r}")
checks.append("veb ichki sinovi")

cmd("papka /tmp/w; papka /tmp/w/ichki; papka /tmp/w/böş")
cmd("yoz /tmp/w/index.html Salom Zamin")
cmd("yoz /tmp/w/ichki/a.txt matn fayli")
cmd("yoz /tmp/w/ichki/uslub.css body{color:red}")
start = len(text())
send("veb 8080 /tmp/w &\r")
wait(r"veb: http://", 20, since=start)
time.sleep(0.5)


def get(path, method="GET", timeout=10, port=None, tries=5):
    last = None
    for attempt in range(tries):
        try:
            c = http.client.HTTPConnection("127.0.0.1", port or HPORT, timeout=timeout)
            c.request(method, path)
            r = c.getresponse()
            body = r.read()
            c.close()
            return r.status, dict((k.lower(), v) for k, v in r.getheaders()), body
        except (ConnectionError, http.client.HTTPException, OSError) as e:
            last = e
            time.sleep(1)
    if tries == 0:
        return None
    fail(f"{method} {path}: {last!r}")


def refused(port):
    """Port yopiq: ulaniş rad etiladi yoki darhol uziladi (javob yöq)."""
    try:
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        c.request("GET", "/")
        c.getresponse().read()
        return False
    except (ConnectionError, http.client.HTTPException, OSError):
        return True


st, h, b = get("/")
check("GET / (index.html)", (st, h.get("content-type"), b.decode()), (200, "text/html; charset=utf-8", "Salom Zamin\n"))
st, h, b = get("/ichki/a.txt")
check("GET fayl", (st, h.get("content-type"), b), (200, "text/plain; charset=utf-8", b"matn fayli\n"))
check("MIME css", get("/ichki/uslub.css")[1].get("content-type"), "text/css; charset=utf-8")
st, h, b = get("/ichki")
check("papka → 301", (st, h.get("location")), (301, "/ichki/"))
st, h, b = get("/ichki/")
if st != 200 or b'href="a.txt"' not in b or b'href="../"' not in b:
    fail(f"papka röyxati: {st} {b[:300]!r}")
checks.append("papka röyxati")
st, h, b = get("/b%C3%B6%C5%9F/")
check("UTF-8 nomli papka (%XX)", st, 200)
check("404", get("/y%C3%B6q.txt")[0], 404)
check("../ taqiqlangan", get("/../tizim/versiya")[0], 403)
check("%2e%2e taqiqlangan", get("/%2e%2e/tizim/versiya")[0], 403)
st, h, b = get("/ichki/a.txt", "HEAD")
check("HEAD", (st, h.get("content-length"), b), (200, "11", b""))
st, h, b = get("/", "POST")
check("POST → 405", (st, h.get("allow")), (405, "GET, HEAD"))
# katta fayl (terminal dasturi, ~120 KB): oqim nazorati, yuzlab segment — xostdagi nusxa bilan
# bayt-bayt soliştiriladi
big_host = os.path.join(os.path.dirname(os.path.abspath(kernel)), "..", "..", "..", "target", "user",
                        "aarch64-unknown-none-softfloat", "release", "terminal")
big_host = os.environ.get("ZAMIN_TERMINAL_BIN", os.path.normpath(big_host))
cmd("nusxa /dasturlar/terminal /tmp/w/katta.bin")
st, h, b = get("/katta.bin", timeout=30)
want = open(big_host, "rb").read() if os.path.exists(big_host) else None
if st != 200 or h.get("content-type") != "application/octet-stream" or int(h.get("content-length", -1)) != len(b):
    fail(f"katta fayl: {st} {h} {len(b)}")
if want is not None and b != want:
    fail(f"katta fayl mazmuni farq qiladi ({len(b)} / {len(want)} bayt)")
checks.append(f"katta fayl ({len(b)} B{', bayt-bayt' if want else ''})")
# ketma-ket köp sörov (ulanişlar joyi böşatilişi)
for i in range(40):
    if get("/ichki/a.txt")[0] != 200:
        fail(f"ketma-ket sörov {i}")
checks.append("40 ketma-ket sörov")
VEBLOG = re.compile(r"^\[\s*\d+s\] \S+ (GET|HEAD|POST) ")


def lcmd(line, timeout=30):
    """Fondagi veb jurnal qatorlari va buyruq aksidan tozalangan çiqiş."""
    return [l for l in cmd(line, timeout) if not VEBLOG.match(l) and l != line]


# loopback: OS içidagi mijoz (yukla) öz serveriga — 127.0.0.1, localhost va öz IP orqali
check("loopback 127.0.0.1", lcmd("yukla 127.0.0.1:8080 /ichki/a.txt"), ["matn fayli"])
check("loopback localhost URL", lcmd("yukla http://localhost:8080/ichki/a.txt"), ["matn fayli"])
check("loopback öz IP", lcmd("yukla 10.0.2.15:8080 /ichki/a.txt"), ["matn fayli"])
lst = lcmd("yukla 127.0.0.1:8080 /ichki/")
if not any('href="a.txt"' in l for l in lst):
    fail(f"loopback papka röyxati: {lst!r}")
checks.append("loopback papka röyxati")
t0 = time.time()
rf = lcmd("yukla 127.0.0.1:9 /")
if time.time() - t0 > 3 or not any("ulanib bölmadi" in l for l in rf):
    fail(f"loopback yopiq port darhol rad etilmadi: {rf!r} ({time.time()-t0:.1f} s)")
checks.append("loopback yopiq port → RST")
pg = lcmd("ping 127.0.0.1")
if not any("4/4" in l for l in pg):
    fail(f"ping 127.0.0.1: {pg!r}")
checks.append("ping 127.0.0.1")
# keep-alive: bitta TCP ulanişda 5 ta ketma-ket sörov
c = http.client.HTTPConnection("127.0.0.1", HPORT, timeout=10)
c.connect()
local = c.sock.getsockname()
for i in range(5):
    c.request("GET", "/ichki/a.txt")
    r = c.getresponse()
    body = r.read()
    if r.status != 200 or body != b"matn fayli\n" or r.getheader("Connection") != "keep-alive":
        fail(f"keep-alive sörov {i}: {r.status} {r.getheader('Connection')}")
    if c.sock is None or c.sock.getsockname() != local:
        fail("keep-alive: ulaniş qayta oçildi")
c.request("GET", "/ichki/a.txt", headers={"Connection": "close"})
r = c.getresponse(); r.read()
check("Connection: close", r.getheader("Connection"), "close")
c.close()
checks.append("keep-alive (5 sörov bitta ulanişda)")
# parallel: 6 ta "jim" ulaniş (sörov yubormaydi) server oqimlarini band qiladi — boşqa
# sörovlar baribir darhol javob olişi kerak (ketma-ket serverda 5 s kutilardi)
idle = [socket.create_connection(("127.0.0.1", HPORT), timeout=10) for _ in range(6)]
time.sleep(0.5)
t0 = time.time()
for i in range(10):
    if get("/ichki/a.txt")[0] != 200:
        fail("parallel sörov")
dt = time.time() - t0
for x in idle:
    x.close()
if dt > 3:
    fail(f"parallel: 10 sörov {dt:.1f} s davom etdi (jim ulanişlar serverni band qildi)")
checks.append(f"parallel ulanişlar (10 sörov {dt:.2f} s, 6 jim ulaniş fonida)")
# server jurnali terminalda
log_ok = re.search(r"GET /ichki/a\.txt 200", text())
if not log_ok:
    fail("server jurnali (GET /ichki/a.txt 200) terminalda yöq")
checks.append("jurnal")


# --- Xizmatlar: qöşiş, holat, jurnal, töxtatiş/boşlaş, qisqa yaşaydigan xizmat (xato holati),
#     qayta yuklanişdan keyin kirişsiz avtomatik işga tuşiş ---
check("xizmat (böş)", cmd("xizmat"), ["  Xizmatlar yöq. Qöşiş: xizmat qöş veb veb 8080 /tmp"])
check("xizmat qöş", cmd("xizmat qöş sayt veb 8081 /dasturlar"), ["  sayt: qöşildi va işga tuşirilmoqda"])
check("xizmat qöş (takror)", cmd("xizmat qöş sayt veb 8081 /"), ["  xizmat: allaqaçon mavjud (-4)", "  [xizmat çiqiş kodi: 1]"])
check("xizmat qöş (dastur yöq)", cmd("xizmat qöş x yöqdastur"), ["  xizmat: topilmadi (-3)", "  [xizmat çiqiş kodi: 1]"])
time.sleep(1.5)
st, h, b = get("/salom", port=SPORT)
want = open(os.path.join(os.path.dirname(big_host), "salom"), "rb").read() if want is not None else None
if st != 200 or (want is not None and b != want):
    fail(f"xizmat: GET /salom {st} {len(b)}")
checks.append("xizmat HTTP")
ls = cmd("xizmat")
if len(ls) != 2 or not re.match(r"^  sayt\s+işlayapti\s+\d+\s+0  test\s+veb 8081 /dasturlar$", ls[1]):
    fail(f"xizmat röyxati: {ls!r}")
checks.append("xizmat röyxati")
jl = cmd("xizmat jurnal sayt")
if not any("veb: http://" in l for l in jl) or not any("GET /salom 200" in l for l in jl):
    fail(f"xizmat jurnali: {jl!r}")
checks.append("xizmat jurnali")
check("xizmat töxtat", cmd("xizmat töxtat sayt"), ["  sayt: töxtatildi"])
time.sleep(1.5)
if not refused(SPORT):
    fail("töxtatilgan xizmat hali javob beryapti")
checks.append("töxtatilgan — javob yöq")
cmd("xizmat boşla sayt")
time.sleep(1.5)
check("xizmat boşla", get("/salom", port=SPORT)[0], 200)
cmd("xizmat qöş qisqa salom")
time.sleep(5)
ls = cmd("xizmat")
row = [l for l in ls if l.startswith("  qisqa")]
if not row or not re.match(r"^  qisqa\s+xato\s+-\s+4\s", row[0]):
    fail(f"qisqa yaşaydigan xizmat 'xato' holatiga ötmadi: {ls!r}")
checks.append("köp yiqiliş → xato")
jl = cmd("xizmat jurnal qisqa")
if sum("Salom!" in l for l in jl) != 5 or jl[-1] != "[xizmat] 60 s da 5 marta tugadi — töxtatildi":
    fail(f"qisqa jurnali: {jl!r}")
checks.append("qisqa jurnali (5 marta)")
check("xizmat öçir", cmd("xizmat öçir qisqa"), ["  qisqa: öçirildi"])
check("xizmat noma'lum", cmd("xizmat töxtat yöq"), ["  xizmat: topilmadi (-3)", "  [xizmat çiqiş kodi: 1]"])
# qayta yuklaş: sozlamalarda saqlangan xizmat kirişsiz işga tuşadi
cmd("saqla")
start = len(text())
send("qayta\r")
wait(r"(parol|password): ", 120, since=start)
time.sleep(2)
st, h, b = get("/salom", port=SPORT, tries=10)
check("qayta yuklanişdan keyin (kirişsiz) xizmat", st, 200)
q.kill()
q.wait()
os.unlink(disk)
print(f"OK seriya veb: {len(checks)} tekşiruv (TCP server, GET/HEAD, index.html, MIME, 301/403/404/405, papka röyxati, katta fayl, keep-alive, parallel ulanişlar; xizmatlar: qöş/töxtat/boşla/jurnal, xato holati, qayta yuklanişda avtomatik)")
