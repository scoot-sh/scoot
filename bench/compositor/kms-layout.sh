#!/usr/bin/env bash
# Compares the numbers below, which scoot/drm.blood and scoot/{seatd,devices}.blood use, with
# the C headers, by a program that opens nothing. Of the sources it reads the DRM requests
# alone; that offsets and events are used so is seen by card/ on a pretended machine and on
# vkms. Needs cc and the headers' folders:
#   kms-layout.sh LIBDRM_DEV LIBINPUT_DEV LIBSEAT_DEV LIBUDEV_DEV
set -euo pipefail
tmp=$(mktemp -d /tmp/blood-screens-layout.XXXXXX)
trap 'rm -r "$tmp"' EXIT
cat > "$tmp/a.c" <<'C'
#include <stddef.h>
#include <stdint.h>
#include <drm.h>
#include <drm_mode.h>
#include <drm/vgem_drm.h>
#include <linux/input-event-codes.h>
#include <libinput.h>
#include <libseat.h>
#define IS(a, b) _Static_assert((a) == (b), #a)
#define AT(s, f, n) IS(offsetof(struct s, f), n)
IS(DRM_IOCTL_VERSION, 0xc0406400);
IS(DRM_IOCTL_MODE_GETRESOURCES, 0xc04064a0);
IS(DRM_IOCTL_MODE_GETCRTC, 0xc06864a1);
IS(DRM_IOCTL_MODE_SETCRTC, 0xc06864a2);
IS(DRM_IOCTL_MODE_SETGAMMA, 0xc02064a5);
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
AT(drm_mode_crtc, gamma_size, 28); AT(drm_mode_crtc, mode_valid, 32); AT(drm_mode_crtc, mode, 36);
AT(drm_mode_crtc_lut, crtc_id, 0); AT(drm_mode_crtc_lut, gamma_size, 4);
AT(drm_mode_crtc_lut, red, 8); AT(drm_mode_crtc_lut, green, 16); AT(drm_mode_crtc_lut, blue, 24);
AT(drm_mode_crtc_page_flip, fb_id, 4); AT(drm_mode_crtc_page_flip, flags, 8); AT(drm_mode_crtc_page_flip, user_data, 16);
IS(DRM_MODE_PAGE_FLIP_EVENT, 1); IS(DRM_EVENT_FLIP_COMPLETE, 2);
AT(drm_event_vblank, user_data, 8); AT(drm_event_vblank, tv_sec, 16); AT(drm_event_vblank, tv_usec, 20); AT(drm_event_vblank, crtc_id, 28); IS(sizeof(struct drm_event_vblank), 32);
AT(libseat_seat_listener, enable_seat, 0); AT(libseat_seat_listener, disable_seat, 8);
AT(libinput_interface, open_restricted, 0); AT(libinput_interface, close_restricted, 8);
IS(LIBINPUT_EVENT_KEYBOARD_KEY, 300); IS(LIBINPUT_EVENT_POINTER_MOTION, 400);
IS(LIBINPUT_EVENT_POINTER_MOTION_ABSOLUTE, 401); IS(LIBINPUT_EVENT_POINTER_BUTTON, 402);
IS(LIBINPUT_EVENT_POINTER_AXIS, 403); IS(LIBINPUT_EVENT_POINTER_SCROLL_WHEEL, 404);
IS(LIBINPUT_EVENT_POINTER_SCROLL_FINGER, 405); IS(LIBINPUT_EVENT_POINTER_SCROLL_CONTINUOUS, 406);
IS(LIBINPUT_POINTER_AXIS_SCROLL_VERTICAL, 0); IS(LIBINPUT_KEY_STATE_PRESSED, 1);
IS(DRM_IOCTL_MODE_GETPROPERTY, 0xc04064aa); IS(DRM_IOCTL_MODE_SETPROPERTY, 0xc01064ab);
AT(drm_mode_get_connector, props_ptr, 16); AT(drm_mode_get_connector, prop_values_ptr, 24);
AT(drm_mode_get_property, prop_id, 16); AT(drm_mode_get_property, name, 24);
AT(drm_mode_connector_set_property, value, 0); AT(drm_mode_connector_set_property, prop_id, 8); AT(drm_mode_connector_set_property, connector_id, 12);
IS(DRM_MODE_DPMS_ON, 0); IS(DRM_MODE_DPMS_OFF, 3);
IS(LIBINPUT_DEVICE_CAP_KEYBOARD, 0); IS(LIBINPUT_DEVICE_CAP_TABLET_TOOL, 3);
IS(LIBINPUT_EVENT_DEVICE_ADDED, 1); IS(LIBINPUT_EVENT_DEVICE_REMOVED, 2);
IS(LIBINPUT_EVENT_TABLET_TOOL_AXIS, 600); IS(LIBINPUT_EVENT_TABLET_TOOL_PROXIMITY, 601);
IS(LIBINPUT_EVENT_TABLET_TOOL_TIP, 602); IS(LIBINPUT_EVENT_TABLET_TOOL_BUTTON, 603);
IS(LIBINPUT_EVENT_GESTURE_SWIPE_BEGIN, 800); IS(LIBINPUT_EVENT_GESTURE_SWIPE_UPDATE, 801); IS(LIBINPUT_EVENT_GESTURE_SWIPE_END, 802);
IS(LIBINPUT_EVENT_GESTURE_PINCH_BEGIN, 803); IS(LIBINPUT_EVENT_GESTURE_PINCH_UPDATE, 804); IS(LIBINPUT_EVENT_GESTURE_PINCH_END, 805);
IS(LIBINPUT_EVENT_GESTURE_HOLD_BEGIN, 806); IS(LIBINPUT_EVENT_GESTURE_HOLD_END, 807);
IS(LIBINPUT_LED_NUM_LOCK, 1); IS(LIBINPUT_LED_CAPS_LOCK, 2); IS(LIBINPUT_LED_SCROLL_LOCK, 4);
IS(LIBINPUT_TABLET_TOOL_PROXIMITY_STATE_IN, 1); IS(LIBINPUT_TABLET_TOOL_TIP_DOWN, 1); IS(LIBINPUT_BUTTON_STATE_PRESSED, 1);
IS(LIBINPUT_TABLET_TOOL_TYPE_PEN, 1); IS(LIBINPUT_TABLET_TOOL_TYPE_ERASER, 2); IS(LIBINPUT_TABLET_TOOL_TYPE_BRUSH, 3);
IS(LIBINPUT_TABLET_TOOL_TYPE_PENCIL, 4); IS(LIBINPUT_TABLET_TOOL_TYPE_AIRBRUSH, 5); IS(LIBINPUT_TABLET_TOOL_TYPE_MOUSE, 6); IS(LIBINPUT_TABLET_TOOL_TYPE_LENS, 7);
IS(BTN_LEFT, 0x110); IS(BTN_MIDDLE, 0x112); IS(BTN_FORWARD, 0x115); IS(BTN_BACK, 0x116);
IS(DRM_IOCTL_MODE_CREATEPROPBLOB, 0xc01064bd); IS(DRM_IOCTL_MODE_DESTROYPROPBLOB, 0xc00464be); IS(DRM_IOCTL_MODE_GETPROPBLOB, 0xc01064ac);
AT(drm_mode_create_blob, length, 8); AT(drm_mode_create_blob, blob_id, 12);
IS(DRM_IOCTL_PRIME_FD_TO_HANDLE, 0xc00c642e); AT(drm_prime_handle, fd, 8);
IS(DRM_IOCTL_GEM_CLOSE, 0x40086409); IS(DRM_IOCTL_MODE_GETPLANE, 0xc02064b6); IS(DRM_IOCTL_MODE_GETPLANERESOURCES, 0xc01064b5);
IS(DRM_IOCTL_MODE_OBJ_GETPROPERTIES, 0xc02064b9); IS(DRM_IOCTL_MODE_ATOMIC, 0xc03864bc); IS(DRM_IOCTL_MODE_ADDFB2, 0xc06864b8);
AT(drm_mode_get_plane, crtc_id, 4); AT(drm_mode_get_plane, fb_id, 8); AT(drm_mode_get_plane, possible_crtcs, 12);
AT(drm_mode_obj_get_properties, count_props, 16); AT(drm_mode_obj_get_properties, obj_id, 20);
IS(DRM_MODE_ATOMIC_ALLOW_MODESET, 0x400); IS(DRM_MODE_ATOMIC_NONBLOCK, 0x200); IS(DRM_MODE_ATOMIC_TEST_ONLY, 0x100);
IS(sizeof(struct drm_color_ctm), 72); IS(DRM_MODE_ROTATE_0, 1);
IS(DRM_IOCTL_GET_CAP, 0xc010640c); IS(DRM_IOCTL_SET_CLIENT_CAP, 0x4010640d); IS(DRM_IOCTL_PRIME_HANDLE_TO_FD, 0xc00c642d);
IS(DRM_IOCTL_SYNCOBJ_CREATE, 0xc00864bf); IS(DRM_IOCTL_SYNCOBJ_DESTROY, 0xc00864c0);
// Newer headers have a point at the end of this one. The kernel takes the shorter form too, as older programs send it.
#define SHORT(a) (((a) & ~(_IOC_SIZEMASK << _IOC_SIZESHIFT)) | ((offsetof(struct drm_syncobj_handle, pad) + 4) << _IOC_SIZESHIFT))
IS(SHORT(DRM_IOCTL_SYNCOBJ_HANDLE_TO_FD), 0xc01064c1); IS(SHORT(DRM_IOCTL_SYNCOBJ_FD_TO_HANDLE), 0xc01064c2);
IS(DRM_IOCTL_SYNCOBJ_QUERY, 0xc01864cb); IS(DRM_IOCTL_SYNCOBJ_TRANSFER, 0xc02064cc);
IS(DRM_IOCTL_SYNCOBJ_TIMELINE_SIGNAL, 0xc01864cd); IS(DRM_IOCTL_SYNCOBJ_EVENTFD, 0xc01864cf);
IS(DRM_IOCTL_VGEM_FENCE_ATTACH, 0xc0106441); IS(DRM_IOCTL_VGEM_FENCE_SIGNAL, 0x40086442);
// The functions called by address have to keep these shapes.
void *(*context)(const struct libinput_interface *, void *, struct udev *) = (void *(*)(const struct libinput_interface *, void *, struct udev *))libinput_udev_create_context;
struct libseat *(*open_seat)(const struct libseat_seat_listener *, void *) = libseat_open_seat;
int (*open_device)(struct libseat *, const char *, int *) = libseat_open_device;
int (*close_device)(struct libseat *, int) = libseat_close_device;
int (*disable)(struct libseat *) = libseat_disable_seat;
int (*dispatch)(struct libseat *, int) = libseat_dispatch;
int (*session)(struct libseat *, int) = libseat_switch_session;
double (*x)(struct libinput_event_pointer *, uint32_t) = libinput_event_pointer_get_absolute_x_transformed;
int (*lit)(struct libinput_device *, enum libinput_device_capability) = libinput_device_has_capability;
void (*lights)(struct libinput_device *, enum libinput_led) = libinput_device_led_update;
struct udev_device *(*node)(struct libinput_device *) = libinput_device_get_udev_device;
unsigned (*vendor)(struct libinput_device *) = libinput_device_get_id_vendor;
unsigned (*product)(struct libinput_device *) = libinput_device_get_id_product;
uint64_t (*usec)(struct libinput_event_gesture *) = libinput_event_gesture_get_time_usec;
int (*fingers)(struct libinput_event_gesture *) = libinput_event_gesture_get_finger_count;
int (*cancelled)(struct libinput_event_gesture *) = libinput_event_gesture_get_cancelled;
double (*dx)(struct libinput_event_gesture *) = libinput_event_gesture_get_dx;
double (*scale)(struct libinput_event_gesture *) = libinput_event_gesture_get_scale;
double (*turn)(struct libinput_event_gesture *) = libinput_event_gesture_get_angle_delta;
struct libinput_tablet_tool *(*tool)(struct libinput_event_tablet_tool *) = libinput_event_tablet_tool_get_tool;
double (*tx)(struct libinput_event_tablet_tool *, uint32_t) = libinput_event_tablet_tool_get_x_transformed;
int (*tilts)(struct libinput_tablet_tool *) = libinput_tablet_tool_has_tilt;
int (*tilted)(struct libinput_event_tablet_tool *) = libinput_event_tablet_tool_tilt_x_has_changed;
double (*tilt)(struct libinput_event_tablet_tool *) = libinput_event_tablet_tool_get_tilt_x;
double (*slider)(struct libinput_event_tablet_tool *) = libinput_event_tablet_tool_get_slider_position;
int (*clicks)(struct libinput_event_tablet_tool *) = libinput_event_tablet_tool_get_wheel_delta_discrete;
uint32_t (*tablet_button)(struct libinput_event_tablet_tool *) = libinput_event_tablet_tool_get_button;
uint64_t (*serial)(struct libinput_tablet_tool *) = libinput_tablet_tool_get_serial;
uint64_t (*tool_id)(struct libinput_tablet_tool *) = libinput_tablet_tool_get_tool_id;
double (*v)(struct libinput_event_pointer *, enum libinput_pointer_axis) = libinput_event_pointer_get_scroll_value_v120;
C
cc -std=gnu11 -Wall -Werror=incompatible-pointer-types -fsyntax-only -I"$1/include" -I"$1/include/libdrm" -I"$2/include" -I"$3/include" -I"$4/include" "$tmp/a.c"
here=$(cd "$(dirname "$0")/../../src"; pwd)
grep -ohE '\b0x[c48]0[0-9a-f]{2}_?64[0-9a-f]{2}\b' "$here"/scoot/*.blood | tr -d _ | sort -u > "$tmp/ours"
sort -u <(grep -oE '\b0x[c48]0[0-9a-f]{2}64[0-9a-f]{2}\b' "$tmp/a.c") > "$tmp/headers"
[ -s "$tmp/ours" ] || { echo "no DRM request found in the sources"; exit 1; }
odd=$(comm -23 "$tmp/ours" "$tmp/headers")
[ -z "$odd" ] || { echo "requests in the sources that are not held against the headers:" $odd; exit 1; }
echo "every number and shape is the headers', and so are the $(wc -l < "$tmp/ours") requests in the sources"
