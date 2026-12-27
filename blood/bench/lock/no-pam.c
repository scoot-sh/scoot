/* A stand-in for libpam, for timing the shipped lockers: it asks nobody and refuses every
   password. ../shipped.py knows it by the text below, and lock/no-pam.sh builds it. */
__attribute__((used)) static const char mark[] = "scoot's bench: a stand-in for libpam that refuses every password";
enum { AUTH_ERR = 7 };

int pam_start(const char *service, const char *user, const void *conv, void **handle) { (void)service, (void)user, (void)conv; *handle = (void *)mark; return 0; }
int pam_authenticate(void *handle, int flags) { (void)handle, (void)flags; return AUTH_ERR; }
int pam_acct_mgmt(void *handle, int flags) { (void)handle, (void)flags; return AUTH_ERR; }
int pam_setcred(void *handle, int flags) { (void)handle, (void)flags; return AUTH_ERR; }
int pam_end(void *handle, int status) { (void)handle, (void)status; return 0; }
const char *pam_strerror(void *handle, int code) { (void)handle, (void)code; return "refused by a stand-in"; }
