/* Blood 0.0.20 can write a function that C calls, but not take its address. */
struct message; struct reply;
int scootpam_converse(int n, const struct message **messages, struct reply **replies, void *talk);
void *scootpam_address(void) { return (void *)scootpam_converse; }
