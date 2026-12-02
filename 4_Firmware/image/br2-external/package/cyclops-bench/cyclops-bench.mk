################################################################################
#
# cyclops-bench
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cyclops-bench/cyclops-bench.mk
# AUTHOR: engineer
# DATE: 2026-10-15
# STATUS: active
#
# The measurement of the image: cyclops-bench (the measurement and the http page), the compilation
# variants of cyclops-solve (variants.conf), the frames and their databases.
#
# No version and no site: Buildroot downloads nothing. The source is the Rust workspace this
# BR2_EXTERNAL tree sits in (4_Firmware/), built in place by cargo, the build directories kept in
# Buildroot's (CARGO_TARGET_DIR) so that the workspace's own target/ is not touched. The compiler
# is the workspace's pinned rustc, through the rustup ci/build-image.sh installed; Buildroot's
# host-rust is never used.
#
# build-variants.sh builds and CHECKS every variant before anything is installed: a wrong variant
# fails this package, with its name, and never reaches the image. It needs what ci/build-image.sh
# prepares: the Rust targets, qemu-user, Ubuntu's ARMv7 toolchain, the frames and databases
# (CYCLOPS_BENCH_DATA, from ci/bench-data.sh) and cyclops-bench built for the build machine
# (CYCLOPS_BENCH_HOST).
#
# The variants are installed in /usr/lib/cyclops-bench/, which the defconfig keeps out of
# Buildroot's own strip (BR2_STRIP_EXCLUDE_DIRS): build-variants.sh strips them itself, each with
# its architecture's strip, and records their SHA-256 after that — the card checks them against it.
#
# Without a version, Buildroot does not see changes to the source: after editing it, by hand,
# `make cyclops-bench-rebuild all`.

CYCLOPS_BENCH_LICENSE = GPL-3.0-only
CYCLOPS_BENCH_DEPENDENCIES = time

CYCLOPS_BENCH_WORKSPACE = $(abspath $(BR2_EXTERNAL_CYCLOPS_PATH)/../..)

# The 32-bit variants (ARMv7, run by the 64-bit kernel through CONFIG_COMPAT) are not aarch64:
# Buildroot's own architecture check (check-bin-arch) would refuse them (trial run 1764). They
# are excluded from it by their directory, taken from variants.conf; ci/build-image.sh checks the
# architecture of every variant against its target instead.
CYCLOPS_BENCH_BIN_ARCH_EXCLUDE = \
	$(foreach name,$(shell awk -F';' '/^[A-Za-z0-9]/ && $$2 !~ /^aarch64-/ { print $$1 }' \
		$(CYCLOPS_BENCH_PKGDIR)/variants.conf),/usr/lib/cyclops-bench/$(name)/)

# CYCLOPS_COMMIT, CYCLOPS_BENCH_DATA and CYCLOPS_BENCH_HOST are exported by ci/build-image.sh.
define CYCLOPS_BENCH_BUILD_CMDS
	WORKSPACE=$(CYCLOPS_BENCH_WORKSPACE) \
		OUT=$(@D) \
		CONF=$(CYCLOPS_BENCH_PKGDIR)/variants.conf \
		TARGET_CC="$(TARGET_CC)" \
		TARGET_CROSS="$(TARGET_CROSS)" \
		STAGING_DIR=$(STAGING_DIR) \
		bash $(CYCLOPS_BENCH_PKGDIR)/build-variants.sh
endef

define CYCLOPS_BENCH_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/cyclops-bench $(TARGET_DIR)/usr/bin/cyclops-bench
	rm -rf $(TARGET_DIR)/usr/lib/cyclops-bench $(TARGET_DIR)/usr/share/cyclops-bench
	mkdir -p $(TARGET_DIR)/usr/lib/cyclops-bench $(TARGET_DIR)/usr/share/cyclops-bench
	cp -a $(@D)/variants/. $(TARGET_DIR)/usr/lib/cyclops-bench/
	rm -f $(TARGET_DIR)/usr/lib/cyclops-bench/verify-*.txt
	cp -a $(CYCLOPS_BENCH_DATA)/frames.txt $(CYCLOPS_BENCH_DATA)/frames \
		$(CYCLOPS_BENCH_DATA)/db $(TARGET_DIR)/usr/share/cyclops-bench/
endef

define CYCLOPS_BENCH_INSTALL_INIT_SYSV
	$(INSTALL) -D -m 0755 $(CYCLOPS_BENCH_PKGDIR)/S90cyclops-bench \
		$(TARGET_DIR)/etc/init.d/S90cyclops-bench
	$(INSTALL) -D -m 0755 $(CYCLOPS_BENCH_PKGDIR)/S95cyclops-bench-run \
		$(TARGET_DIR)/etc/init.d/S95cyclops-bench-run
endef

$(eval $(generic-package))
