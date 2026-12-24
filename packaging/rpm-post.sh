#!/bin/sh
# Apply the udev rule shipped with MicDeck right away (and drop it again on
# removal), limited to DJI devices. Never fails the package transaction.
# Used as post-install and post-remove script of both the RPM and the DEB.
#
# Skipped where no udev daemon runs (chroot, container or image build):
# there the rule simply takes effect at the next boot.
if [ -S /run/udev/control ] && command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload-rules >/dev/null 2>&1 || :
    udevadm trigger --subsystem-match=usb --attr-match=idVendor=2ca3 >/dev/null 2>&1 || :
fi
exit 0
