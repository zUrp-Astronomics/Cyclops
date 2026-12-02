################################################################################
#
# cyclops-phd2-bench
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cyclops-phd2-bench/cyclops-phd2-bench.mk
# AUTHOR: engineer
# DATE: 2026-10-18 (#195)
# STATUS: active
#
# The PHD2 measurement image's program and what its third scenario solves (4_Firmware/image/
# README.md, "The PHD2 measurement image"):
# - /usr/bin/cyclops-phd2-bench (4_Firmware/bench/, its second binary): the scenarios through
#   PHD2's API, the sampler, the page on port 80 — started at boot by /etc/init.d/S90cyclops-phd2
#   (the page) and S95cyclops-phd2-run (the scenarios);
# - /usr/bin/cyclops-solve, without the camera;
# - /usr/share/cyclops-phd2/: the IMX296's synthetic frames (1456 x 1088, R10_CSI2P, at the two
#   pointings of solve/README.md) and their database, imx296-16mm, with its record, made by
#   ci/bench-data.sh as for the measurement image; frames.txt lists them (bench/src/manifest.rs).
# Built by the workspace's pinned rustc (build.sh says how, and what it checks), as the other
# Cyclops programs are.
#
# No version and no site: Buildroot downloads nothing. The source is the Rust workspace this
# BR2_EXTERNAL tree sits in, built in place by cargo, its build directories in Buildroot's
# (CARGO_TARGET_DIR). Without a version Buildroot does not see changes to the source:
# ci/image-phd2.sh rebuilds the package every time; by hand, `make cyclops-phd2-bench-rebuild all`.

CYCLOPS_PHD2_BENCH_LICENSE = GPL-3.0-only
CYCLOPS_PHD2_BENCH_DEPENDENCIES = phd2

CYCLOPS_PHD2_BENCH_WORKSPACE = $(abspath $(BR2_EXTERNAL_CYCLOPS_PATH)/../..)

# CYCLOPS_RUSTC, CYCLOPS_PHD2_DATA and the rustup variables are exported by ci/image-phd2.sh.
define CYCLOPS_PHD2_BENCH_BUILD_CMDS
	WORKSPACE=$(CYCLOPS_PHD2_BENCH_WORKSPACE) \
		OUT=$(@D) \
		TARGET_CC="$(TARGET_CC)" \
		bash $(CYCLOPS_PHD2_BENCH_PKGDIR)/build.sh
endef

define CYCLOPS_PHD2_BENCH_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/cyclops-phd2-bench $(TARGET_DIR)/usr/bin/cyclops-phd2-bench
	$(INSTALL) -D -m 0755 $(@D)/cyclops-solve $(TARGET_DIR)/usr/bin/cyclops-solve
	rm -rf $(TARGET_DIR)/usr/share/cyclops-phd2
	mkdir -p $(TARGET_DIR)/usr/share/cyclops-phd2/frames $(TARGET_DIR)/usr/share/cyclops-phd2/db
	cp -a $(CYCLOPS_PHD2_DATA)/frames/imx296-*.cyraw $(TARGET_DIR)/usr/share/cyclops-phd2/frames/
	cp -a $(CYCLOPS_PHD2_DATA)/db/imx296-16mm.t3db $(CYCLOPS_PHD2_DATA)/db/imx296-16mm.record \
		$(TARGET_DIR)/usr/share/cyclops-phd2/db/
	{ grep '^#' $(CYCLOPS_PHD2_DATA)/frames.txt; grep '^image=imx296-' $(CYCLOPS_PHD2_DATA)/frames.txt; } \
		> $(TARGET_DIR)/usr/share/cyclops-phd2/frames.txt
endef

define CYCLOPS_PHD2_BENCH_INSTALL_INIT_SYSV
	$(INSTALL) -D -m 0755 $(CYCLOPS_PHD2_BENCH_PKGDIR)/S90cyclops-phd2 \
		$(TARGET_DIR)/etc/init.d/S90cyclops-phd2
	$(INSTALL) -D -m 0755 $(CYCLOPS_PHD2_BENCH_PKGDIR)/S95cyclops-phd2-run \
		$(TARGET_DIR)/etc/init.d/S95cyclops-phd2-run
endef

$(eval $(generic-package))
