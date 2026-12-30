/* A pretended PAM. The made-up password picks what its "modules" do. */
#include <malloc.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>

struct message { int style; const char *text; };
struct reply { char *text; int code; };
struct conv { int (*ask)(int, const struct message **, struct reply **, void *); void *data; };

/* last: what PAM said last, which its end has to be told. */
static struct { struct conv conv; char got[512]; int last; } now;
/* 1 for each rule the checker broke, and how many handles are open. */
int fake_broken, fake_open;
int fake_faults(void) { int b = fake_broken + 100 * fake_open; return b; }

/* Asks one message; the answer goes to now.got. */
static int ask(int style, const char *text) {
  struct message m = {style, text}; const struct message *p = &m; struct reply *r = (void *)1;
  int code = now.conv.ask(1, &p, &r, now.conv.data);
  if (code) { if (r) fake_broken++; return code; }
  if (!r) { fake_broken++; return 19; }
  now.got[0] = 0;
  if (r->text) { strncpy(now.got, r->text, sizeof now.got - 1); memset(r->text, 0, strlen(r->text)); free(r->text); }
  else if (style == 1) fake_broken++;
  free(r);
  return 0;
}

int pam_start(const char *service, const char *user, const struct conv *conv, void **handle) {
  /* As the real one, it leaves the handle alone if it fails early. */
  if (strcmp(service, "scootlock") || !*user) return 26;
  if (!strcmp(user, "handless")) { *handle = 0; return 0; }
  if (!strcmp(user, "halfway")) { fake_open++; *handle = &now; return now.last = 4; }
  /* One long name has to end where it ends. */
  if (user[0] == 'l' && strlen(user) != 40) fake_broken++;
  now.conv = *conv; *handle = &now; fake_open++; now.last = 0;
  return 0;
}

static int authenticate(void *h, int flags) {
  if (h != &now || flags != 1) fake_broken++;
  /* A reader that has gone ends what a module starts, and not the checker. */
  raise(SIGPIPE);
  if (system("kill -13 $$") != SIGPIPE) fake_broken++;
  int code = ask(1, "Password: ");
  if (code) return code;
  if (!strcmp(now.got, "twice")) { if (ask(1, "Again: ") || strcmp(now.got, "twice")) fake_broken++; return 0; }
  if (!strcmp(now.got, "code")) return ask(2, "One-time code: ");
  if (!strcmp(now.got, "style")) return ask(9, "?");
  if (!strcmp(now.got, "said")) { ask(4, "Touch the key"); ask(3, 0); ask(3, "It did not work"); return 7; }
  if (!strcmp(now.got, "nobody")) return 10;
  if (!strcmp(now.got, "many")) {
    /* As many as there can be, and only the last one is a question. */
    struct message m = {3, 0}, q = {1, "P"}; const struct message *p[32]; struct reply *out[2] = {0, (void *)-1};
    for (int i = 0; i < 32; i++) p[i] = i == 31 ? &q : &m;
    int code = now.conv.ask(32, p, out, now.conv.data); struct reply *r = out[0];
    /* Beside the place for its answer it writes nothing. */
    if (code || out[1] != (void *)-1 || !r || r[0].text || !r[31].text || strcmp(r[31].text, "many")) { fake_broken++; return 7; }
    free(r[31].text); free(r);
    return 0;
  }
  if (!strcmp(now.got, "mixed")) {
    /* The password, then a question that gets no answer: all or nothing. */
    struct message a = {1, "P"}, b = {2, "Q"}; const struct message *p[2] = {&a, &b}; struct reply *r = (void *)1;
    code = now.conv.ask(2, p, &r, now.conv.data);
    if (code != 19 || r) fake_broken++;
    /* What was refused is given back, too. */
    b.style = 9;
    size_t before = mallinfo2().uordblks;
    for (int i = 0; i < 500; i++) now.conv.ask(2, p, &r, now.conv.data);
    if (mallinfo2().uordblks > before + 500 * 16) fake_broken++;
    p[1] = 0; r = (void *)1;
    if (now.conv.ask(2, p, &r, now.conv.data) != 19 || r) fake_broken++;
    if (now.conv.ask(33, p, &r, now.conv.data) != 19 || now.conv.ask(0, p, &r, now.conv.data) != 19 || now.conv.ask(-1, p, &r, now.conv.data) != 19) fake_broken++;
    if (now.conv.ask(1, 0, &r, now.conv.data) != 19 || now.conv.ask(1, p, 0, now.conv.data) != 19 || now.conv.ask(1, p, &r, 0) != 19) fake_broken++;
    return 7;
  }
  return !strcmp(now.got, "right") || !strcmp(now.got, "expired") || !strcmp(now.got, "gone") || !strcmp(now.got, "stale") ? 0 : 7;
}

int pam_authenticate(void *h, int flags) { return now.last = authenticate(h, flags); }

int pam_acct_mgmt(void *h, int flags) {
  if (h != &now || flags != 1) fake_broken++;
  return now.last = !strcmp(now.got, "expired") ? 12 : !strcmp(now.got, "gone") ? 13 : 0;
}

/* The password was given: whoever asks now must not get it again. */
int pam_setcred(void *h, int flags) {
  int stale = !strcmp(now.got, "stale");
  if (h != &now || flags != 0x10 || ask(1, "Password: ") != 19) fake_broken++;
  return stale ? 17 : 0;
}

int pam_end(void *h, int status) { if (h != &now || status != now.last) fake_broken++; fake_open--; memset(now.got, 0, sizeof now.got); return 0; }

const char *pam_strerror(void *h, int code) {
  (void)h;
  switch (code) {
  case 4: return "System error"; case 10: return "User not known"; case 13: return "Account has expired";
  case 17: return "Failure setting credentials"; case 19: return "Conversation error"; case 26: return "Critical error";
  }
  return 0;
}
