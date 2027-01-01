# What a shell runs on entry so that agents find Blood's own skill, of the very version the
# shell has: links to it in .claude/skills and .agents/skills (blood-nix's blood-skill-install).
# A folder or link of one's own in their place stays. `BLOOD_SKILL_INSTALL=0` leaves it out.
{ lib, blood }:
let
  skill = "${blood.passthru.skill}/share/skills/blood/blood";
in
''
  # Only in a checkout of scoot: the shell may be entered from anywhere.
  if [ "''${BLOOD_SKILL_INSTALL:-1}" != 0 ] && [ -z "''${CI:-}" ] &&
    scoot_root=$(git rev-parse --show-toplevel 2> /dev/null) &&
    [ -e "$scoot_root/nix/blood-skill.nix" ]; then
    # Its link to another version goes first: the tool would put the new link into the old folder.
    for scoot_link in "$scoot_root"/.claude/skills/blood "$scoot_root"/.agents/skills/blood; do
      case $(readlink "$scoot_link") in
        ${skill}) ;;
        /nix/store/*-blood-skill-*) rm -f "$scoot_link" ;;
      esac
    done
    ${lib.getExe' blood.passthru.skillInstall "blood-skill-install"} --root "$scoot_root" ||
      echo "could not link Blood's skill: \`blood guide\` has most of it" >&2
  fi
  unset scoot_root scoot_link
''
