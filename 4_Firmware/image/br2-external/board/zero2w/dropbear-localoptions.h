/*
 * SOURCE: cyclops — 4_Firmware/image/br2-external/board/zero2w/dropbear-localoptions.h
 * AUTHOR: engineer
 * DATE: 2026-10-15
 * STATUS: active
 *
 * Appended to dropbear's localoptions.h (BR2_PACKAGE_DROPBEAR_LOCALOPTIONS_FILE). The image's
 * root has an empty password, on purpose, for the HDMI console: on the network, only a key logs
 * in. Password authentication is not compiled into the server at all, and the init script passes
 * `-s` besides (board/zero2w/post-build.sh writes /etc/default/dropbear). ci/build-image.sh checks
 * both on the built server.
 */
#define DROPBEAR_SVR_PASSWORD_AUTH 0
#define DROPBEAR_SVR_PAM_AUTH 0
#define DROPBEAR_SVR_PUBKEY_AUTH 1
