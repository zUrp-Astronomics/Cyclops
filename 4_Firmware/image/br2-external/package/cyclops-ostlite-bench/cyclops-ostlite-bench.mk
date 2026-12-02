################################################################################
#
# cyclops-ostlite-bench
#
################################################################################
#
# The OST-lite measurement image's program and what its solver solves when the sensor does not
# answer (4_Firmware/image/README.md, "The OST-lite measurement image"):
# - /usr/bin/cyclops-ostlite-bench (4_Firmware/bench/): the states, the report, the page on port 80,
#   OST's web front on port 8080 — started at boot by /etc/init.d/S90cyclops-ostlite (the servers) and
#   S95cyclops-ostlite-run (the states);
# - /usr/share/cyclops-ostlite/: the IMX296's synthetic frames (1456 x 1088, R10_CSI2P, at the two
#   pointings of solve/README.md), frames.txt, made by ci/bench-data.sh as for the other images;
#   their database, imx296-16mm, is the cyclops-camera package's, linked as db/.
# Built by the workspace's pinned rustc (build.sh says how, and what it checks).
#
# No version and no site: Buildroot downloads nothing. The source is the Rust workspace this
# BR2_EXTERNAL tree sits in, built in place by cargo, its build directories in Buildroot's
# (CARGO_TARGET_DIR). Without a version Buildroot does not see changes to the source:
# ci/image-ostlite.sh rebuilds the package every time.

CYCLOPS_OSTLITE_BENCH_LICENSE = GPL-3.0-only
CYCLOPS_OSTLITE_BENCH_DEPENDENCIES = cyclops-camera ostserver

CYCLOPS_OSTLITE_BENCH_WORKSPACE = $(abspath $(BR2_EXTERNAL_CYCLOPS_PATH)/../..)

# CYCLOPS_RUSTC, CYCLOPS_CAMERA_DATA and the rustup variables are exported by ci/image-ostlite.sh.
define CYCLOPS_OSTLITE_BENCH_BUILD_CMDS
	WORKSPACE=$(CYCLOPS_OSTLITE_BENCH_WORKSPACE) \
		OUT=$(@D) \
		TARGET_CC="$(TARGET_CC)" \
		bash $(CYCLOPS_OSTLITE_BENCH_PKGDIR)/build.sh
endef

define CYCLOPS_OSTLITE_BENCH_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/cyclops-ostlite-bench $(TARGET_DIR)/usr/bin/cyclops-ostlite-bench
	rm -rf $(TARGET_DIR)/usr/share/cyclops-ostlite
	mkdir -p $(TARGET_DIR)/usr/share/cyclops-ostlite/frames
	cp -a $(CYCLOPS_CAMERA_DATA)/frames/imx296-*.cyraw $(TARGET_DIR)/usr/share/cyclops-ostlite/frames/
	ln -sfn ../cyclops/db $(TARGET_DIR)/usr/share/cyclops-ostlite/db
	{ grep '^#' $(CYCLOPS_CAMERA_DATA)/frames.txt; grep '^image=imx296-' $(CYCLOPS_CAMERA_DATA)/frames.txt; } \
		> $(TARGET_DIR)/usr/share/cyclops-ostlite/frames.txt
endef

define CYCLOPS_OSTLITE_BENCH_INSTALL_INIT_SYSV
	$(INSTALL) -D -m 0755 $(CYCLOPS_OSTLITE_BENCH_PKGDIR)/S90cyclops-ostlite \
		$(TARGET_DIR)/etc/init.d/S90cyclops-ostlite
	$(INSTALL) -D -m 0755 $(CYCLOPS_OSTLITE_BENCH_PKGDIR)/S95cyclops-ostlite-run \
		$(TARGET_DIR)/etc/init.d/S95cyclops-ostlite-run
endef

$(eval $(generic-package))
