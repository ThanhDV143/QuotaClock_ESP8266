# SD Pro recovery and manual updates

The project unit booted the official SmartClock-OSS 1.3.2 release and then the QuotaClock `1.3.2-qc.1` lab image after owner-authorized OTA updates. Its original firmware version, PCB revision, full flash backup and serial restore still require separate evidence.

## Before installing the QuotaClock firmware

1. Confirm the PCB, UART pads and flash identity on an approved test unit. Plug the 3.3 V logic adapter into the PC first and confirm its COM port.
2. Establish a working wired recovery path and record a full backup with its size and SHA-256. Keep it private. An update image is only a firmware artifact.
3. Check the test image against `firmware-test.json` and the exact model, layout and firmware currently installed. The hash detects an artifact mismatch.
4. Arrange stable power and a short bench window with someone available to see the display. Use the clock's authorized OTA page and watch it through its reboot. When the unit is reachable, verify the version, storage, clock and Wi-Fi from the setup network.
5. Validate pairing, device expiry, offline display, photo and weather behavior, and the recovery path before treating an image as gift-ready.

The QuotaClock overlay restricts the management UI to the clock's WPA2 setup network and requires its password in both normal and recovery mode. Expect the clock to display setup details when it enters recovery. If the clock fails to boot or the setup UI is unavailable, fall back to the verified board-specific UART procedure.

The stock restoration route depends on the exact board and backup. [Pinned upstream migration and recovery notes](https://github.com/michaeldale/smartclock-oss/blob/b214f309943307f74587251d7144b11a9f604c11/docs/MIGRATION.md)

## Clear owner data before handoff

On the clock's protected setup page, remove your photos and reset the clock settings. Resetting removes the display pairing key and the saved Wi-Fi settings. Photos and the setup password have separate controls. Set a recipient-specific password and verify the clock displays no prior quota or owner photo. On the owner's PC, unpair while online, disable opt-in startup and sources, and remove any exported images separately.

