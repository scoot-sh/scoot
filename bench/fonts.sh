# shellcheck shell=bash
# fonts.sh, sourced: the fonts that the tests and the scripts here draw with. They
# lie in SCOOT_TEST_FONTS, which `nix develop .#blood` and `.#blood-ci` set
# (nix/blood-apps.nix); scootui/test_fonts.blood reads the same for the tests.
# Gives FONT, unless it is set, and JET, the folder of JetBrains Mono.
for font in dejavu/DejaVuSans.ttf jetbrains-mono/JetBrainsMono-{Regular,Light,Bold}.ttf jetbrains-mono/JetBrainsMono-Regular.otf 'jetbrains-mono/JetBrainsMono[wght].ttf'; do
    [ -f "${SCOOT_TEST_FONTS:-}/$font" ] || { echo "SCOOT_TEST_FONTS (${SCOOT_TEST_FONTS:-not set}) has no $font: run this inside \`nix develop .#blood-ci\`, or set it to what that shell says" >&2; exit 2; }
done
FONT=${FONT:-$SCOOT_TEST_FONTS/dejavu/DejaVuSans.ttf} JET=${JET:-$SCOOT_TEST_FONTS/jetbrains-mono}
