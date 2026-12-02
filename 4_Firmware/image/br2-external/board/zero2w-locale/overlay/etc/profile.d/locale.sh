# SOURCE: cyclops — 4_Firmware/image/br2-external/board/zero2w-locale/overlay/etc/profile.d/locale.sh
# AUTHOR: engineer
# DATE: 2026-10-16
# STATUS: active
#
# Sourced by /etc/profile in every login shell (the HDMI console, ssh) of the OST and camera
# images, whose overlays include board/zero2w-locale/overlay. btop stops at start without a UTF-8
# locale ("No UTF-8 locale detected!"): the images generate en_US.UTF-8
# (BR2_GENERATE_LOCALE="en_US.UTF-8" in their defconfigs, in English like the rest of the image)
# and this exports it, so that `btop` starts with no option. Study E7 of the Cyclops workshop
# (Recalbox and Show-me webcam, 2026-10-16), § 7.
export LANG=en_US.UTF-8
