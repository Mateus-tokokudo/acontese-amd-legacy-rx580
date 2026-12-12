#!/usr/bin/perl
# Resumo do play.log de uma partida (fps, ms, espera pela GPU, draws, esperas da fila): perl resumo_log.pl <pasta> [segundos descartados no mundo, padrão 60]
use strict; use warnings;
my ($pasta, $desc) = @ARGV; $desc //= 60;
open(my $fh, '<', "$pasta/play.log") or die "sem play.log em $pasta";
sub ts { my ($t) = @_; $t =~ /T(\d+):(\d+):([\d.]+)Z/ or return undef; return $1*3600+$2*60+$3; }
my ($mundo, @fps, @ms, @gpu, @draws, %s, $ns, %ct, $nct, $gq, @set, @wait, %why, %whyms, $nl, @white);
while (my $l = <$fh>) {
    $l =~ s/\e\[[0-9;]*m//g;
    my ($t) = $l =~ /^(\S+Z)/; my $x = defined $t ? ts($t) : undef;
    if ($l =~ /larp_gpu::host: ([\d.]+) fps, ([\d.]+) ms\/frame \(([\d.]+) ms preparing.*?([\d.]+) ms on the GPU.*?(\d+) draws\/frame/) {
        my ($f, $m, $g, $d) = ($1, $2, $4, $5);
        $mundo = $x if !defined $mundo && $d >= 1000;
        next unless defined $mundo && $x - $mundo >= $desc;
        push @fps, $f; push @ms, $m; push @gpu, $g; push @draws, $d;
        next;
    }
    next unless defined $mundo && defined $x && $x - $mundo >= $desc;
    if ($l =~ /submissions sent ahead per frame: ([\d.]+) in ([\d.]+) settles, ([\d.]+) ms waiting/) {
        $nl++; push @set, $2; push @wait, $3; $s{sub} += $1;
        if ($l =~ /lists in the air ([\d.]+)(?:, the compare's result area ([\d.]+))?/) { $why{air} += $1; $why{area} += ($2 // 0); }
        for my $k (['sync', qr/a synchronous submission or present ([\d.]+)/], ['valor', qr/a wait for a memory value ([\d.]+)/],
                   ['stale', qr/title memory changed under shader writes ([\d.]+)/], ['leitura', qr/title memory read ([\d.]+)/],
                   ['fence', qr/a blocking fence wait ([\d.]+)/]) { $why{$k->[0]} += $1 if $l =~ $k->[1]; }
    }
    if ($l =~ /of the waiting for the card in settles.*?present ([\d.]+) ms.*?lists in the air ([\d.]+)(?:, the compare's result area ([\d.]+))?/) {
        $whyms{sync} += $1; $whyms{air} += $2; $whyms{area} += ($3 // 0); $whyms{n}++;
    }
    if ($l =~ /the card's time by what ran.*?graphics queue ([\d.]+) ms.*?\): (.*?); the draws of all pipelines/) {
        $nct++; $gq += $1;
        for my $e (split /; /, $2) { $ct{$1} += $2 if $e =~ /^(.*) ([\d.]+) \(([\d.]+), ([\d.]+)\)$/; }
    }
}
sub med { my @a = sort { $a <=> $b } @_; return @a ? $a[int(@a/2)] : 0; }
sub pct { my ($p, @a) = @_; @a = sort { $a <=> $b } @a; return @a ? $a[int($p*$#a)] : 0; }
printf "amostras %d | fps mediana %.1f p10 %.1f p90 %.1f | ms mediana %.1f | espera pela GPU mediana %.1f ms | draws mediana %d\n",
    scalar @fps, med(@fps), pct(0.1, @fps), pct(0.9, @fps), med(@ms), med(@gpu), med(@draws);
if (open(my $g, '<', "$pasta/gpu.csv")) {
    my (@l, @t, @c, @m); <$g>;
    while (<$g>) { s/\r?\n$//; my (undef, $a, $b, $cc, $mm) = split /,/; next unless defined $b && $b ne ''; push @l, $a; push @t, $b; push @c, $cc if defined $cc && $cc ne ''; push @m, $mm if defined $mm && $mm ne ''; }
    my $n = @l; my $from = int($n * 0.5);
    printf "GPU 3D (Windows, 2a metade da rodada, %d amostras): larp %.1f%%, total %.1f%% (outros %.1f%%)\n",
        $n - $from, med(@l[$from .. $n - 1]), med(@t[$from .. $n - 1]), med(@t[$from .. $n - 1]) - med(@l[$from .. $n - 1]) if $n > 2;
    my $k = @c; my $f2 = int($k * 0.5);
    printf "CPU do larp (2a metade): %.2f nucleos; thread mais ocupada %.0f%% de um nucleo\n", med(@c[$f2 .. $k - 1]), 100 * med(@m[$f2 .. $k - 1]) if $k > 2 && @m == $k;
}
if ($nl) {
    printf "settles/quadro %.2f (espera %.1f ms) | por motivo/quadro: listas no ar %.2f, area %.2f, sync %.2f, valor %.2f, stale %.2f, leitura %.2f, fence %.2f\n",
        med(@set), med(@wait), map { ($why{$_} // 0) / $nl } qw(air area sync valor stale leitura fence);
}
printf "espera ms/quadro: listas no ar %.1f, area %.1f, sync %.1f\n", map { $whyms{$_} / $whyms{n} } qw(air area sync) if $whyms{n};
if ($nct) {
    printf "perfil (%d relatórios): trabalho %.1f ms/quadro\n", $nct, $gq / $nct;
    my $i = 0;
    for my $k (sort { $ct{$b} <=> $ct{$a} } keys %ct) { printf "  %7.3f  %s\n", $ct{$k} / $nct, substr($k, 0, 110); last if ++$i >= 14; }
}
