#!/usr/bin/env perl
# notify-shapes.pl SEED COUNT: random stacks of cards, one JSON object a line.
use strict; use warnings; use utf8; binmode STDOUT, ':utf8';
my ($seed, $count) = @ARGV; srand($seed);
sub pick { $_[rand @_] } sub yes { rand() < ($_[0] // .5) ? 'true' : 'false' }
sub str { my $s = shift; $s =~ s/(["\\])/\\$1/g; $s =~ s/\n/\\n/g; $s =~ s/\t/\\t/g; qq("$s") }
my @w = ('a', 'to', 'the', 'word', 'Message', 'notification', 'incomprehensibilities', 'WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW', '12:30', 'é', '漢字仮名', '한국어텍스트', '…', '-', 'x' x 90);
my @glue = (' ', ' ', ' ', ' ', ' ', '  ', "\n", " \n ", "\n\n", "\t", ' <b>', '</b> ', ' <i>', '</i>', '<u>', '</u> ', ' &amp; ', '<br/>', '');
sub text { my ($n, $tags) = @_; my $s = pick('', '', '', ' ', "\n"); for (1..rand $n) { $s .= pick(@w) . pick($tags ? @glue : @glue[0..9]) } $s }
# The Rust layout leaves tabs out when it measures a label but not when it cuts it.
sub label { my $s = text(3); $s =~ s/[\t\n]/ /g; $s }
for (1..$count) {
  my $now = 1_766_500_000_000 + int rand 9e9; my @n; my $cards = pick(0, 1, 1, 2, 2, 3, 4, 6);
  for my $id (1..$cards) { my @a = map { str(pick('default', 'open', 'x', 'y')), str(label()) } 1..pick(0, 0, 0, 1, 2, 3, 6);
    push @n, sprintf '{"id":%d,"app":%s,"entry":"","summary":%s,"body":%s,"critical":%s,"value":%d,"image":%s,"actions":[%s],"created":%d}',
      $id, str(pick('mail', 'Firefox', 'scootnotify', 'An App With Quite A Long Name That Goes On And On For Ever', '')), str(text(pick(2, 4, 12))), str(text(pick(1, 5, 30, 80), 1)), yes(.2), pick(-1, -1, -1, 0, 40, 100), yes(.3), join(',', @a), $now - int pick(0, rand 1e5, rand 5e6, rand 2e8) }
  my $cols = pick(1, 2, 5, 9, 14, 30, 90);
  printf '{"width":%d,"border":%d,"radius":%d,"visible":%d,"lines":%d,"em":%d,"track":%d,"now":%d,"map":%s,"notes":[%s],"relative":%s,"twelve":%s,"left":%s,"deck":%s,"pill":%s,"dot":%s}' . "\n",
    pick(400, 400, 400, 200, 260, 320, 520, 800, 120), pick(0, 1, 2, 8), pick(0, 8, 14, 40), pick(1, 3, 3, 5), pick(1, 2, 5, 5, 20), pick(13, 13, 11, 17, 26), pick(0, 0, 0, 1, -1), $now,
    (rand() < .3 ? sprintf('[%d,%d,%d]', 1 + rand 6, 1 + rand $cols, $cols) : '[]'), join(',', @n), yes(.7), yes(.3), yes(.3), yes(.3), yes(.2), yes(.2);
}
