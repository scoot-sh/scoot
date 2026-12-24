#!/usr/bin/env bash
# Compares the numbers in scoot/drm.blood and scoot/seatd.blood with the C
# headers, by a program that opens nothing. Needs cc and the headers' folders:
#   kms-layout.sh LIBDRM_DEV LIBINPUT_DEV LIBSEAT_DEV LIBUDEV_DEV
set -euo pipefail
tmp=$(mktemp -d /tmp/blood-screens-layout.XXXXXX)
trap 'rm -r "$tmp"' EXIT
cat > "$tmp/a.c" <<'C'
#include <stddef.h>
#include <stdint.h>
#include <drm.h>
#include <drm_mode.h>
#include <linux/input-event-codes.h>
#include <libinput.h>
#include <libseat.h>
#define IS(a, b) _Static_assert((a) == (b), #a)
#define AT(s, f, n) IS(offsetof(struct s, f), n)
IS(DRM_IOCTL_VERSION, 0xc0406400);
IS(DRM_IOCTL_MODE_GETRESOURCES, 0xc04064a0);
IS(DRM_IOCTL_MODE_SETCRTC, 0xc06864a2);
IS(DRM_IOCTL_MODE_GETENCODER, 0xc01464a6);
IS(DRM_IOCTL_MODE_GETCONNECTOR, 0xc05064a7);
IS(DRM_IOCTL_MODE_ADDFB, 0xc01c64ae);
IS(DRM_IOCTL_MODE_RMFB, 0xc00464af);
IS(DRM_IOCTL_MODE_PAGE_FLIP, 0xc01864b0);
IS(DRM_IOCTL_MODE_CREATE_DUMB, 0xc02064b2);
IS(DRM_IOCTL_MODE_MAP_DUMB, 0xc01064b3);
IS(DRM_IOCTL_MODE_DESTROY_DUMB, 0xc00464b4);
AT(drm_version, name_len, 16); AT(drm_version, name, 24);
AT(drm_mode_card_res, crtc_id_ptr, 8); AT(drm_mode_card_res, connector_id_ptr, 16);
AT(drm_mode_card_res, count_crtcs, 36); AT(drm_mode_card_res, count_connectors, 40);
AT(drm_mode_get_connector, encoders_ptr, 0); AT(drm_mode_get_connector, modes_ptr, 8);
AT(drm_mode_get_connector, count_modes, 32); AT(drm_mode_get_connector, count_props, 36);
AT(drm_mode_get_connector, count_encoders, 40); AT(drm_mode_get_connector, encoder_id, 44);
AT(drm_mode_get_connector, connector_id, 48); AT(drm_mode_get_connector, connector_type, 52);
AT(drm_mode_get_connector, connector_type_id, 56); AT(drm_mode_get_connector, connection, 60);
IS(sizeof(struct drm_mode_modeinfo), 68);
AT(drm_mode_modeinfo, hdisplay, 4); AT(drm_mode_modeinfo, vdisplay, 14);
AT(drm_mode_modeinfo, type, 32); IS(DRM_MODE_TYPE_PREFERRED, 8);
AT(drm_mode_get_encoder, encoder_id, 0); AT(drm_mode_get_encoder, possible_crtcs, 12);
AT(drm_mode_fb_cmd, fb_id, 0); AT(drm_mode_fb_cmd, width, 4); AT(drm_mode_fb_cmd, pitch, 12);
AT(drm_mode_fb_cmd, bpp, 16); AT(drm_mode_fb_cmd, depth, 20); AT(drm_mode_fb_cmd, handle, 24);
AT(drm_mode_create_dumb, height, 0); AT(drm_mode_create_dumb, width, 4); AT(drm_mode_create_dumb, bpp, 8);
AT(drm_mode_create_dumb, handle, 16); AT(drm_mode_create_dumb, pitch, 20); AT(drm_mode_create_dumb, size, 24);
AT(drm_mode_map_dumb, offset, 8);
AT(drm_mode_crtc, set_connectors_ptr, 0); AT(drm_mode_crtc, count_connectors, 8);
AT(drm_mode_crtc, crtc_id, 12); AT(drm_mode_crtc, fb_id, 16); AT(drm_mode_crtc, x, 20);
AT(drm_mode_crtc, mode_valid, 32); AT(drm_mode_crtc, mode, 36);
AT(drm_mode_crtc_page_flip, fb_id, 4); AT(drm_mode_crtc_page_flip, flags, 8); AT(drm_mode_crtc_page_flip, user_data, 16);
IS(DRM_MODE_PAGE_FLIP_EVENT, 1); IS(DRM_EVENT_FLIP_COMPLETE, 2);
AT(drm_event_vblank, user_data, 8); IS(sizeof(struct drm_event_vblank), 32);
AT(libseat_seat_listener, enable_seat, 0); AT(libseat_seat_listener, disable_seat, 8);
AT(libinput_interface, open_restricted, 0); AT(libinput_interface, close_restricted, 8);
IS(LIBINPUT_EVENT_KEYBOARD_KEY, 300); IS(LIBINPUT_EVENT_POINTER_MOTION, 400);
IS(LIBINPUT_EVENT_POINTER_MOTION_ABSOLUTE, 401); IS(LIBINPUT_EVENT_POINTER_BUTTON, 402);
IS(LIBINPUT_EVENT_POINTER_AXIS, 403); IS(LIBINPUT_EVENT_POINTER_SCROLL_WHEEL, 404);
IS(LIBINPUT_EVENT_POINTER_SCROLL_FINGER, 405); IS(LIBINPUT_EVENT_POINTER_SCROLL_CONTINUOUS, 406);
IS(LIBINPUT_POINTER_AXIS_SCROLL_VERTICAL, 0); IS(LIBINPUT_KEY_STATE_PRESSED, 1);
IS(BTN_LEFT, 0x110); IS(BTN_MIDDLE, 0x112); IS(BTN_FORWARD, 0x115); IS(BTN_BACK, 0x116);
// The functions called by address have to keep these shapes.
void *(*context)(const struct libinput_interface *, void *, struct udev *) = (void *(*)(const struct libinput_interface *, void *, struct udev *))libinput_udev_create_context;
struct libseat *(*open_seat)(const struct libseat_seat_listener *, void *) = libseat_open_seat;
int (*open_device)(struct libseat *, const char *, int *) = libseat_open_device;
int (*close_device)(struct libseat *, int) = libseat_close_device;
int (*disable)(struct libseat *) = libseat_disable_seat;
int (*dispatch)(struct libseat *, int) = libseat_dispatch;
int (*session)(struct libseat *, int) = libseat_switch_session;
double (*x)(struct libinput_event_pointer *, uint32_t) = libinput_event_pointer_get_absolute_x_transformed;
double (*v)(struct libinput_event_pointer *, enum libinput_pointer_axis) = libinput_event_pointer_get_scroll_value_v120;
C
cc -std=gnu11 -Wall -Werror=incompatible-pointer-types -fsyntax-only -I"$1/include" -I"$1/include/libdrm" -I"$2/include" -I"$3/include" -I"$4/include" "$tmp/a.c"
echo "every number and shape is the headers'"
