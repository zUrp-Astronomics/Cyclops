// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/gpio_v2.h, the GPIO character device v2 for any toolchain's headers
// AUTHOR: engineer
// DATE: 2026-10-16 (#109)
// STATUS: active
//
// The HAT's backend (src/hat_linux.cpp) uses the GPIO character device's v2 interface (Linux 5.10
// and later): it is the one that carries the pull-up the HAT's keys need. The running kernel has
// it (the images' Linux is 6.12); a toolchain's kernel headers may predate it — Buildroot 2026.08's
// Bootlin aarch64 glibc stable toolchain, the images', carries Linux 5.4's, which have neither v2 nor
// the bias flags (#109). The interface is the kernel's ABI, not the headers': when <linux/gpio.h>
// does not define it, the part the backend uses is defined here, copied verbatim (comments taken
// out) from the image kernel's own include/uapi/linux/gpio.h (raspberrypi/linux at 21b410140c47,
// Linux 6.12.61: lines 23, 45-51, 72-86, 96-99, 108-112, 130-138, 148-151, 167-173,
// 195-204, 516-519): the structures, their layout and the ioctl numbers
// are those the kernel reads. With headers of 5.10 or later (the CI's, a PC's), <linux/gpio.h>
// defines them and nothing here is compiled.
//
// The copied part is the Linux kernel's UAPI, under its own licence:
//   SPDX-License-Identifier: GPL-2.0-only WITH Linux-syscall-note
//   Copyright (C) 2016 Linus Walleij
// The syscall note lets a program of any licence use it; this one is GPL-3.0-only.
#pragma once

#include <linux/const.h>
#include <linux/gpio.h>
#include <linux/ioctl.h>
#include <linux/types.h>

#ifndef GPIO_V2_GET_LINE_IOCTL

#ifndef _BITULL
#define _BITULL(x) (1ULL << (x))
#endif

// Line 23 (5.4's headers have the size, 32, written in each array, and not this name).
#ifndef GPIO_MAX_NAME_SIZE
#define GPIO_MAX_NAME_SIZE 32
#endif

#define GPIO_V2_LINES_MAX 64

#define GPIO_V2_LINE_NUM_ATTRS_MAX 10

enum gpio_v2_line_flag {
	GPIO_V2_LINE_FLAG_USED			= _BITULL(0),
	GPIO_V2_LINE_FLAG_ACTIVE_LOW		= _BITULL(1),
	GPIO_V2_LINE_FLAG_INPUT			= _BITULL(2),
	GPIO_V2_LINE_FLAG_OUTPUT		= _BITULL(3),
	GPIO_V2_LINE_FLAG_EDGE_RISING		= _BITULL(4),
	GPIO_V2_LINE_FLAG_EDGE_FALLING		= _BITULL(5),
	GPIO_V2_LINE_FLAG_OPEN_DRAIN		= _BITULL(6),
	GPIO_V2_LINE_FLAG_OPEN_SOURCE		= _BITULL(7),
	GPIO_V2_LINE_FLAG_BIAS_PULL_UP		= _BITULL(8),
	GPIO_V2_LINE_FLAG_BIAS_PULL_DOWN	= _BITULL(9),
	GPIO_V2_LINE_FLAG_BIAS_DISABLED		= _BITULL(10),
	GPIO_V2_LINE_FLAG_EVENT_CLOCK_REALTIME	= _BITULL(11),
	GPIO_V2_LINE_FLAG_EVENT_CLOCK_HTE	= _BITULL(12),
};

struct gpio_v2_line_values {
	__aligned_u64 bits;
	__aligned_u64 mask;
};

enum gpio_v2_line_attr_id {
	GPIO_V2_LINE_ATTR_ID_FLAGS		= 1,
	GPIO_V2_LINE_ATTR_ID_OUTPUT_VALUES	= 2,
	GPIO_V2_LINE_ATTR_ID_DEBOUNCE		= 3,
};

struct gpio_v2_line_attribute {
	__u32 id;
	__u32 padding;
	union {
		__aligned_u64 flags;
		__aligned_u64 values;
		__u32 debounce_period_us;
	};
};

struct gpio_v2_line_config_attribute {
	struct gpio_v2_line_attribute attr;
	__aligned_u64 mask;
};

struct gpio_v2_line_config {
	__aligned_u64 flags;
	__u32 num_attrs;
	/* Pad to fill implicit padding and reserve space for future use. */
	__u32 padding[5];
	struct gpio_v2_line_config_attribute attrs[GPIO_V2_LINE_NUM_ATTRS_MAX];
};

struct gpio_v2_line_request {
	__u32 offsets[GPIO_V2_LINES_MAX];
	char consumer[GPIO_MAX_NAME_SIZE];
	struct gpio_v2_line_config config;
	__u32 num_lines;
	__u32 event_buffer_size;
	/* Pad to fill implicit padding and reserve space for future use. */
	__u32 padding[5];
	__s32 fd;
};

#define GPIO_V2_GET_LINE_IOCTL _IOWR(0xB4, 0x07, struct gpio_v2_line_request)
#define GPIO_V2_LINE_GET_VALUES_IOCTL _IOWR(0xB4, 0x0E, struct gpio_v2_line_values)
#define GPIO_V2_LINE_SET_VALUES_IOCTL _IOWR(0xB4, 0x0F, struct gpio_v2_line_values)

#endif // GPIO_V2_GET_LINE_IOCTL

// The ABI, whichever header defined it: the sizes the kernel's own headers give these structures
// (static_assert there too, include/uapi/linux/gpio.h's users in drivers/gpio/gpiolib-cdev.c).
static_assert(sizeof(struct gpio_v2_line_values) == 16, "struct gpio_v2_line_values: not the kernel's layout");
static_assert(sizeof(struct gpio_v2_line_config) == 272, "struct gpio_v2_line_config: not the kernel's layout");
static_assert(sizeof(struct gpio_v2_line_request) == 592, "struct gpio_v2_line_request: not the kernel's layout");
