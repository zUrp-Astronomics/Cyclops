################################################################################
#
# wxwidgets
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/wxwidgets/wxwidgets.mk
# AUTHOR: engineer
# DATE: 2026-10-18 (#195)
# STATUS: active
#
# wxWidgets 3.2.11, the GTK 3 port, for PHD2 (package/phd2/), in the PHD2 measurement image only:
# Buildroot 2026.08 has no wxWidgets at all. The stable series PHD2 2.6.14 builds against (the
# PPA's PHD2 is built on Ubuntu's 3.2); 3.2.11 is that series' release before 3.2.12, which was
# published on 2026-10-10, too recent to take (a version at least two weeks old). The release
# archive, not GitHub's archive of the tag: the tag's lacks the submodules the build needs.
#
# What PHD2 links (its thirdparty/thirdparty.cmake: aui core base adv html net) is in the default
# build; off, what PHD2 never uses and what would pull libraries in: OpenGL, WebView, the media
# control, wxWebRequest, the secret store, GTK printing, libnotify, SDL, XTest, TIFF, LZMA,
# libmspack; the regular expressions and NanoSVG are wx's own. No tests, samples or demos.
# PHD2 finds it through wx-config, with --prefix pointing at the staging directory
# (package/phd2/phd2.mk).
#
# wxWidgets' configure refuses the options it does not know, and Buildroot passes every
# autotools package its own (--disable-static, --disable-nls, --disable-doc …): the check is
# turned off (--disable-option-checking); wxWidgets builds its shared libraries anyway.

WXWIDGETS_VERSION = 3.2.11
WXWIDGETS_SOURCE = wxWidgets-$(WXWIDGETS_VERSION).tar.bz2
WXWIDGETS_SITE = https://github.com/wxWidgets/wxWidgets/releases/download/v$(WXWIDGETS_VERSION)
WXWIDGETS_LICENSE = wxWindows Library Licence 3.1 (LGPL-2.0+ with an exception)
WXWIDGETS_LICENSE_FILES = docs/licence.txt docs/lgpl.txt
WXWIDGETS_INSTALL_STAGING = YES
WXWIDGETS_DEPENDENCIES = host-pkgconf libgtk3 expat jpeg libpng zlib xlib_libX11 xlib_libXxf86vm
WXWIDGETS_CONF_OPTS = \
	--disable-option-checking \
	--with-gtk=3 \
	--with-cxx=14 \
	--disable-debug \
	--disable-tests \
	--without-subdirs \
	--disable-precomp-headers \
	--disable-gtktest \
	--disable-sdltest \
	--without-opengl \
	--disable-glcanvasegl \
	--disable-webview \
	--disable-mediactrl \
	--disable-webrequest \
	--without-libcurl \
	--disable-secretstore \
	--without-gtkprint \
	--without-gnomevfs \
	--without-libnotify \
	--without-sdl \
	--without-xtest \
	--without-libtiff \
	--without-liblzma \
	--without-libmspack \
	--with-libpng=sys \
	--with-libjpeg=sys \
	--with-zlib=sys \
	--with-expat=sys \
	--with-regex=builtin \
	--with-nanosvg

# wx-config is installed as a link to its absolute path, /usr/lib/wx/config/<its name>, which in
# the staging directory points out of it, at the build machine: made relative there, so that PHD2's
# CMake finds it with the staging directory as its prefix.
define WXWIDGETS_STAGING_WX_CONFIG_RELATIVE
	ln -sf ../lib/wx/config/$$(basename $$(readlink $(STAGING_DIR)/usr/bin/wx-config)) \
		$(STAGING_DIR)/usr/bin/wx-config
endef
WXWIDGETS_POST_INSTALL_STAGING_HOOKS += WXWIDGETS_STAGING_WX_CONFIG_RELATIVE

$(eval $(autotools-package))
