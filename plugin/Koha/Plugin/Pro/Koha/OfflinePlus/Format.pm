package Koha::Plugin::Pro::Koha::OfflinePlus::Format;

# Pure helpers for the KohaPlus file format (docs/format.md).
# No Koha dependencies, so this module is unit tested in t/format.t.

use Modern::Perl;
use Carp qw(croak);
use Digest::SHA qw(sha1_hex);
use IO::Compress::Gzip qw(gzip $GzipError);
use IO::Uncompress::Gunzip qw(gunzip $GunzipError);
use JSON ();
use MIME::Base64 qw(encode_base64);

use Koha::Plugin::Pro::Koha::OfflinePlus::I18N;

use Exporter 'import';
our @EXPORT_OK = qw(
    random_bytes uuid_v4 new_serial new_access_key
    rfc3339 parse_rfc3339 add_days_ymd
    to_json_bytes gzip_bytes decode_file is_gzip
    check_transactions_doc parse_koc merge_transactions
    item_status money
);

our $EXPORT_FORMAT = 'kohaplus-export';
our $TX_FORMAT     = 'kohaplus-transactions';
our $VERSION_MAX   = 1;

my $UUID_RE   = qr/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
my $SERIAL_RE = qr/^kp-[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
my $TS_RE     = qr/^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.\d+)?(Z|[+-]\d{2}:\d{2})$/;
my $DATE_RE   = qr/^\d{4}-\d{2}-\d{2}$/;

# Messages come from the I18N catalogue. Callers may pass a translator; English otherwise.
sub _i18n { $_[0] // Koha::Plugin::Pro::Koha::OfflinePlus::I18N->new('en') }
my $MONEY_RE  = qr/^-?\d+\.\d{2}$/;

sub random_bytes {
    my ($n) = @_;
    open my $fh, '<:raw', '/dev/urandom' or croak "Cannot read /dev/urandom: $!";
    my $buf;
    my $got = read( $fh, $buf, $n );
    close $fh;
    croak 'Short read from /dev/urandom' unless defined $got && $got == $n;
    return $buf;
}

sub uuid_v4 {
    my @b = unpack 'C16', random_bytes(16);
    $b[6] = ( $b[6] & 0x0f ) | 0x40;
    $b[8] = ( $b[8] & 0x3f ) | 0x80;
    my $h = join '', map { sprintf '%02x', $_ } @b;
    return join '-', substr( $h, 0, 8 ), substr( $h, 8, 4 ), substr( $h, 12, 4 ), substr( $h, 16, 4 ), substr( $h, 20 );
}

sub new_serial { return 'kp-' . uuid_v4() }

sub new_access_key {
    my $k = encode_base64( random_bytes(32), '' );
    $k =~ tr{+/}{-_};
    $k =~ s/=+$//;
    return $k;
}

# rfc3339('2026-12-08', '17:45:00', -21600) -> 2026-12-08T17:45:00-06:00
sub rfc3339 {
    my ( $ymd, $hms, $offset_seconds ) = @_;
    my $sign = $offset_seconds < 0 ? '-' : '+';
    my $abs  = abs $offset_seconds;
    return sprintf '%sT%s%s%02d:%02d', $ymd, $hms, $sign, int( $abs / 3600 ), int( ( $abs % 3600 ) / 60 );
}

# Returns { year, month, day, hour, minute, second, tz } where tz is like "-0600" or "UTC".
sub parse_rfc3339 {
    my ($s) = @_;
    return unless defined $s && $s =~ $TS_RE;
    my %p = ( year => $1, month => $2, day => $3, hour => $4, minute => $5, second => $6 );
    my $tz = $7;
    $tz =~ s/://;
    $p{tz} = $tz eq 'Z' ? 'UTC' : $tz;
    return \%p;
}

# Calendar arithmetic on YYYY-MM-DD without DateTime (days may be negative).
sub add_days_ymd {
    my ( $ymd, $days ) = @_;
    my ( $y, $m, $d ) = split /-/, $ymd;
    my $jd = _days_from_civil( $y, $m, $d ) + $days;
    return sprintf '%04d-%02d-%02d', _civil_from_days($jd);
}

sub _days_from_civil {
    my ( $y, $m, $d ) = @_;
    $y -= $m <= 2 ? 1 : 0;
    my $era = int( ( $y >= 0 ? $y : $y - 399 ) / 400 );
    my $yoe = $y - $era * 400;
    my $doy = int( ( 153 * ( $m + ( $m > 2 ? -3 : 9 ) ) + 2 ) / 5 ) + $d - 1;
    my $doe = $yoe * 365 + int( $yoe / 4 ) - int( $yoe / 100 ) + $doy;
    return $era * 146097 + $doe - 719468;
}

sub _civil_from_days {
    my ($z) = @_;
    $z += 719468;
    my $era = int( ( $z >= 0 ? $z : $z - 146096 ) / 146097 );
    my $doe = $z - $era * 146097;
    my $yoe = int( ( $doe - int( $doe / 1460 ) + int( $doe / 36524 ) - int( $doe / 146096 ) ) / 365 );
    my $y   = $yoe + $era * 400;
    my $doy = $doe - ( 365 * $yoe + int( $yoe / 4 ) - int( $yoe / 100 ) );
    my $mp  = int( ( 5 * $doy + 2 ) / 153 );
    my $d   = $doy - int( ( 153 * $mp + 2 ) / 5 ) + 1;
    my $m   = $mp + ( $mp < 10 ? 3 : -9 );
    return ( $y + ( $m <= 2 ? 1 : 0 ), $m, $d );
}

sub money {
    my ($n) = @_;
    return sprintf '%.2f', $n // 0;
}

sub to_json_bytes {
    my ($doc) = @_;
    return JSON->new->utf8->canonical->encode($doc);
}

sub gzip_bytes {
    my ($bytes) = @_;
    my $out;
    gzip( \$bytes => \$out, Minimal => 1 ) or croak "gzip failed: $GzipError";
    return $out;
}

sub is_gzip {
    my ($bytes) = @_;
    return defined $bytes && length $bytes >= 2 && substr( $bytes, 0, 2 ) eq "\x1f\x8b";
}

# Unpacks gzip if needed and classifies the file.
# Returns ( kind, payload ): ('json', $hashref) or ('koc', $text). Dies with a readable message.
sub decode_file {
    my ( $bytes, $i18n ) = @_;
    my $T = _i18n($i18n);
    die $T->t('file_empty') . "\n" unless defined $bytes && length $bytes;
    if ( is_gzip($bytes) ) {
        my $plain;
        gunzip( \$bytes => \$plain ) or die $T->t( 'file_gunzip', error => $GunzipError ) . "\n";
        $bytes = $plain;
    }
    $bytes =~ s/^\xEF\xBB\xBF//;    # BOM
    if ( $bytes =~ /^\s*\{/ ) {
        my $doc = eval { JSON->new->utf8->decode($bytes) };
        die $T->t('file_bad_json') . "\n" unless ref $doc eq 'HASH';
        return ( 'json', $doc );
    }
    return ( 'koc', $bytes ) if $bytes =~ /^Version=/ || $bytes =~ /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}[^\t]*\t(?:issue|return|payment)\t/m;
    die $T->t('file_unknown') . "\n";
}

# Checks a transactions document. Returns a list of problems; empty means OK.
sub check_transactions_doc {
    my ( $doc, $i18n ) = @_;
    my $T = _i18n($i18n);
    my @err;
    return ( $T->t('doc_not_object') ) unless ref $doc eq 'HASH';
    if ( ( $doc->{format} // '' ) eq $EXPORT_FORMAT ) {
        return ( $T->t('doc_is_export') );
    }
    push @err, $T->t('doc_unknown_format') unless ( $doc->{format} // '' ) eq $TX_FORMAT;
    push @err, $T->t('doc_newer')
        if ( $doc->{version} // 0 ) > $VERSION_MAX;
    push @err, $T->t('doc_bad_serial') unless ( $doc->{serial} // '' ) =~ $SERIAL_RE;
    push @err, $T->t('doc_no_workstation') unless ref $doc->{workstation} eq 'HASH' && length( $doc->{workstation}{name} // '' );
    push @err, $T->t('doc_no_transactions') unless ref $doc->{transactions} eq 'ARRAY';
    return @err if @err;

    my $i = 0;
    for my $t ( @{ $doc->{transactions} } ) {
        $i++;
        my $type = $t->{type} // '';
        push @err, $T->t( 'tx_bad_id', n => $i ) unless ( $t->{id} // '' ) =~ $UUID_RE;
        push @err, $T->t( 'tx_bad_type', n => $i ) unless $type =~ /^(?:checkout|return|renew|payment)$/;
        push @err, $T->t( 'tx_bad_time', n => $i ) unless parse_rfc3339( $t->{at} );
        if ( $type =~ /^(?:checkout|renew|payment)$/ ) {
            push @err, $T->t( 'tx_no_card', n => $i ) unless length( $t->{cardnumber} // '' );
        }
        if ( $type =~ /^(?:checkout|return|renew)$/ ) {
            push @err, $T->t( 'tx_no_barcode', n => $i ) unless length( $t->{barcode} // '' );
        }
        if ( $type =~ /^(?:checkout|renew)$/ ) {
            push @err, $T->t( 'tx_bad_due', n => $i ) unless ( $t->{due_date} // '' ) =~ $DATE_RE;
        }
        if ( $type eq 'payment' ) {
            push @err, $T->t( 'tx_bad_amount', n => $i ) unless ( $t->{amount} // '' ) =~ $MONEY_RE && $t->{amount} > 0;
            push @err, $T->t( 'tx_no_payment_type', n => $i ) unless length( $t->{payment_type} // '' );
        }
    }
    return @err;
}

# Converts Koha's tab-separated .koc file into KohaPlus transactions.
# Each line gets an id derived from its content, so re-importing the same .koc skips duplicates.
sub parse_koc {
    my ( $text, %opt ) = @_;
    my $offset   = $opt{offset_seconds} // 0;
    my $due_days = $opt{loan_days} // 14;
    my $T        = _i18n( $opt{i18n} );
    my ( @tx, @bad );
    my $n = 0;
    for my $line ( split /\r?\n/, $text ) {
        $n++;
        next if $line =~ /^\s*$/ || $line =~ /^Version=/;
        my @f = split /\t/, $line;
        my ( $date, $hms ) = ( $f[0] // '' ) =~ /^(\d{4}-\d{2}-\d{2}) (\d{2}:\d{2}:\d{2})/;
        unless ($date) { push @bad, $T->t( 'koc_bad_date', n => $n ); next }
        my $action = $f[1] // '';
        my %t = ( at => rfc3339( $date, $hms, $offset ), source => 'koc' );
        if ( $action eq 'issue' && @f >= 4 ) {
            %t = ( %t, type => 'checkout', cardnumber => $f[2], barcode => $f[3], due_date => add_days_ymd( $date, $due_days ) );
        } elsif ( $action eq 'return' && @f >= 3 ) {
            %t = ( %t, type => 'return', barcode => $f[2] );
        } elsif ( $action eq 'payment' && @f >= 4 ) {
            %t = ( %t, type => 'payment', cardnumber => $f[2], amount => money( $f[3] ), payment_type => 'CASH' );
        } else {
            push @bad, $T->t( 'koc_bad_action', n => $n, action => $action );
            next;
        }
        $t{id} = _id_from_text("koc\t$line");
        push @tx, \%t;
    }
    return ( \@tx, \@bad );
}

sub _id_from_text {
    my $h = sha1_hex(shift);
    substr( $h, 12, 1 ) = '4';
    substr( $h, 16, 1 ) = ( qw(8 9 a b) )[ hex( substr( $h, 16, 1 ) ) % 4 ];
    return join '-', substr( $h, 0, 8 ), substr( $h, 8, 4 ), substr( $h, 12, 4 ), substr( $h, 16, 4 ), substr( $h, 20, 12 );
}

# Merges batches [{ workstation => name, transactions => [...] }], dropping ids seen before
# (in %$seen or earlier in the batches) and sorting by time. Returns (\@merged, $dupe_count).
sub merge_transactions {
    my ( $batches, $seen ) = @_;
    $seen ||= {};
    my ( @all, %here );
    my $dupes = 0;
    for my $b (@$batches) {
        for my $t ( @{ $b->{transactions} } ) {
            if ( $seen->{ $t->{id} } || $here{ $t->{id} }++ ) { $dupes++; next }
            push @all, { %$t, workstation => $b->{workstation} };
        }
    }
    my %epoch = map { $_->{id} => _sort_key( $_->{at} ) } @all;
    @all = sort { $epoch{ $a->{id} } cmp $epoch{ $b->{id} } } @all;
    return ( \@all, $dupes );
}

# UTC sort key for an RFC 3339 time, so mixed offsets sort correctly.
sub _sort_key {
    my $p = parse_rfc3339(shift) or return '';
    my $mins = ( _days_from_civil( $p->{year}, $p->{month}, $p->{day} ) * 24 + $p->{hour} ) * 60 + $p->{minute};
    if ( $p->{tz} ne 'UTC' ) {
        my ( $s, $hh, $mm ) = $p->{tz} =~ /^([+-])(\d{2})(\d{2})$/;
        my $off = $hh * 60 + $mm;
        $mins += $s eq '-' ? $off : -$off;
    }
    return sprintf '%012d%02d', $mins + 10**9, $p->{second};
}

# Item status for the export, from raw Koha item fields.
sub item_status {
    my (%i) = @_;
    return 'withdrawn'     if $i{withdrawn};
    return 'lost'          if $i{itemlost};
    return 'checked_out'   if $i{onloan_to};
    return 'on_hold_shelf' if $i{waiting_for};
    return 'in_transit'    if $i{in_transit};
    return 'not_for_loan'  if $i{notforloan} && $i{notforloan} > 0;
    return 'damaged'       if $i{damaged};
    return 'available';
}

1;
