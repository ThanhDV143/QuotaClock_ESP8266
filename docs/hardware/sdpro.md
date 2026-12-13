# SD Pro hardware and firmware

## Observed on the project unit

- The original web updater identified the device as **SD Pro** and linked to the [JUZIPi SD Pro repository](https://github.com/JUZIPi-tech/SD_PRO). The original firmware version and PCB revision were unavailable.
- Windows enumerated zero COM ports and no new USB device during a direct USB connection using data-capable cables. The SD Pro unit documented by upstream has a power-only USB connection and uses board-level UART for recovery. [Upstream hardware notes](https://github.com/michaeldale/smartclock-oss/blob/b214f309943307f74587251d7144b11a9f604c11/docs/specifications/hardware.md#serial--recovery)
- Owner-authorized OTA installed **SmartClock-OSS V1.3.2**. The official `SDPro_SmartClockOSS_v1.3.2.bin` matched the published SHA-256 `aa3a232418a06bf189d9f7e72493688b4357f27876a1c782d7f827d71d4999c0`. The image header reported ESP8266, 4 MB, DIO and 40 MHz. [Pinned release](https://github.com/michaeldale/smartclock-oss/releases/tag/v1.3.2)
- The device responded on its setup Wi-Fi after OTA and then on the home LAN. The status endpoint confirmed normal mode, mounted storage, working Wi-Fi, and local time in `ICT`.
- The owner approved the initial OTA before bringing a USB–UART adapter. The original flash contents and the physical recovery procedure remain unverified on this board.
- A second owner-authorized OTA installed the QuotaClock lab overlay `1.3.2-qc.1`. The clock rejoined the home LAN in normal mode with mounted storage, ICT time, updated Hanoi weather and QuotaClock protocol 1. The [verification log](../verification.md) records the device checks.

## Wired recovery and release checks

Identify the PCB and confirm the UART pads with the matching board documentation. Use a USB–UART adapter with 3.3 V logic and verify serial enumeration before accessing the board. Record flash identity and the physical recovery procedure. An image header describes the image configuration. Physical flash size, exact board revision and the recovery path need separate evidence. [Upstream migration notes](https://github.com/michaeldale/smartclock-oss/blob/b214f309943307f74587251d7144b11a9f604c11/docs/MIGRATION.md)
