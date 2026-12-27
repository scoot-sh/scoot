# Sourced: alone PID prints the PSS in KB that a program has when no other copy of
# it runs. Scripts that run a program twice at once, to compare it with itself, would
# else see half of its text in each, and one that runs once looks larger than it.
alone() {
  awk -v exe="$(readlink /proc/$1/exe)" '/^[0-9a-f]+-[0-9a-f]+ / { own = ($6 == exe) } /^Rss:/ && own { t += $2 } /^Pss:/ && !own { t += $2 } END { print t }' /proc/$1/smaps
}
