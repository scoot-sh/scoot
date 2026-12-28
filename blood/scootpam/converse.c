#include <signal.h>
/* A write to a reader that has gone must not end the checker, but what PAM starts (pam_exec) is
   to end by it as usual: a program inherits what is ignored, not what is heard. */
static void heard(int signal) { (void)signal; }
void scootpam_hear_pipes(void) { signal(SIGPIPE, heard); }

/* Blood 0.0.20 can write a function that C calls, but not take its address. */
struct message; struct reply;
int scootpam_converse(int n, const struct message **messages, struct reply **replies, void *talk);
void *scootpam_address(void) { return (void *)scootpam_converse; }
