#!/usr/bin/env python3
"""Sinov uçun soxta SNTP server (faqat verify.sh): UDP PORT da 48 baytlik mijoz sörovlariga
qat'iy vaqt bilan javob beradi. QEMU user tarmoğida mehmon uni 10.0.2.2 da köradi.
Foydalanish: fake_ntp.py PORT UNIX_VAQT [JURNAL]"""
import socket, struct, sys
port, unix = int(sys.argv[1]), int(sys.argv[2])
log = open(sys.argv[3], "a") if len(sys.argv) > 3 else None
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("0.0.0.0", port))
while True:
    data, addr = s.recvfrom(512)
    if len(data) < 48 or data[0] & 7 != 3:
        continue
    ntp = unix + 2208988800
    p = bytearray(48)
    p[0] = (0 << 6) | (4 << 3) | 4   # LI=0, VN=4, Mode=4 (server)
    p[1] = 2                          # stratum 2
    p[12:16] = b"ZMN\0"
    p[24:32] = data[40:48]            # originate = mijoz transmit
    p[32:40] = struct.pack(">II", ntp, 0)
    p[40:48] = struct.pack(">II", ntp, 0x80000000)  # +0.5 s
    s.sendto(bytes(p), addr)
    if log:
        log.write(f"javob {addr[0]}:{addr[1]}\n"); log.flush()
