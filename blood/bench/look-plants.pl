#!/usr/bin/env perl
# look-plants.pl BLOOD_DIR SCRATCH [N...]: plants each bug of look-plants.txt in
# a copy and says whether the tests of its package notice.
use strict; use warnings; use File::Basename;
my ($dir, $scratch, @only) = @ARGV;
open my $f, '<', dirname($0) . '/look-plants.txt' or die;
my @bugs = grep { !/^#/ && /\S/ } <$f>;
system("rm -rf $scratch; rsync -a --exclude .blood $dir/ $scratch/") == 0 or die;
# A folder of what is built that belongs to another copy is refused.
$ENV{BLOOD_DB} = "$scratch/.blood";
$| = 1;
my ($caught, $n) = (0, 0);
for my $i (0 .. $#bugs) {
    next if @only && !grep { $_ == $i + 1 } @only;
    chomp $bugs[$i];
    my ($name, $old, $new) = $bugs[$i] =~ /^(\S+) :: (.*?) ==> ?(.*)$/ or die "line: $bugs[$i]";
    s/\\n/\n/g for $old, $new;
    my $path = "$scratch/$name";
    open my $r, '<', $path or die $path; my $was = do { local $/; <$r> }; close $r;
    my $at = index $was, $old; die "not found in $name: $old" if $at < 0;
    my $now = $was; substr($now, $at, length $old) = $new;
    open my $w, '>', $path; print $w $now; close $w;
    my ($package) = $name =~ m{^([^/]+)}; $package = "$scratch/$package";
    my $said = `cd $package && blood test . --timeout 60 2>&1`; my $ok = $? == 0;
    my ($first) = $said =~ /^\w+\.(.*?) \(depth.*\n\s+(?:fail|timeout)/m;
    my $broken = $said =~ /^(refused .*|\[load\].*|\[check\].*)/m ? $1 : '';
    my $says = $ok ? "MISSED: $old => $new" : defined $first ? "caught by: $first" : "DOES NOT COMPILE: " . substr $broken, 0, 300;
    $n++; $caught++ if defined $first && !$ok;
    print $i + 1, " $name: $says\n";
    open $w, '>', $path; print $w $was; close $w;
}
print "$caught of $n caught\n"; system("rm -rf $scratch");
exit($caught == $n ? 0 : 1);
