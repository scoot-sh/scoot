/* What Blood asks of a Mac. All of it is public Apple API; no system setting is changed. */
#include <stddef.h>
#include <stdint.h>

enum { SMAC_NONE, SMAC_SCREENS, SMAC_OPENED, SMAC_CLOSED, SMAC_FOCUSED, SMAC_AWAY, SMAC_FRAMED, SMAC_KEY, SMAC_LINE, SMAC_QUIT, SMAC_REFUSED, SMAC_TITLE };

struct smac_event { uint64_t window; uint64_t number; int32_t kind; int32_t x, y, w, h; int32_t flag; };
struct smac_screen { uint64_t id; int32_t x, y, w, h; int32_t ux, uy, uw, uh; };

int32_t smac_start(void);
int32_t smac_allowed(const char *bundle, int32_t ask);
void smac_choose(const char *bundle);
void smac_watch(void);
int32_t smac_screens(struct smac_screen *out, size_t room);
int32_t smac_next(struct smac_event *out, int32_t wait_ms);
int32_t smac_line(uint8_t *out, size_t room);
int32_t smac_title(uint64_t window, uint8_t *out, size_t room);
int32_t smac_bundle(uint64_t window, uint8_t *out, size_t room);
int32_t smac_hand(void);
void smac_place(uint64_t window, int32_t x, int32_t y, int32_t w, int32_t h, int32_t resize, uint64_t number);
void smac_focus(uint64_t window);
void smac_focus_none(void);
int32_t smac_settle(int32_t wait_ms);
int32_t smac_key(uint32_t code, int32_t shift, uint32_t number);
void smac_border(int32_t shown, int32_t x, int32_t y, int32_t w, int32_t h);
void smac_bar(int32_t shown, int32_t x, int32_t y, int32_t w, int32_t h, const char *left, const char *right);
