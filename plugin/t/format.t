#!/usr/bin/perl
# Tests for the pure KohaPlus format helpers. Run from plugin/: prove -I. -It/lib t/
use strict;
use warnings;
use Test::More;
use JSON ();
use FindBin;
use File::Spec;

use Koha::Plugin::Pro::Koha::OfflinePlus::Format qw(
    uuid_v4 new_serial new_access_key rfc3339 parse_rfc3339 add_days_ymd
    to_json_bytes gzip_bytes decode_file is_gzip check_transactions_doc
    parse_koc merge_transactions item_status money
);

my $examples = File::Spec->catdir( $FindBin::Bin, '..', '..', 'examples' );
sub slurp { my $p = shift; open my $fh, '<:raw', $p or die "$p: $!"; local $/; <$fh> }

subtest 'ids and keys' => sub {
    my %seen;
    for ( 1 .. 200 ) {
        my $u = uuid_v4();
        like $u, qr/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/ or last;
        ok !$seen{$u}++, 'unique' or last;
    }
    like new_serial(), qr/^kp-[0-9a-f-]{36}$/, 'serial shape';
    like new_access_key(), qr/^[A-Za-z0-9_-]{43}$/, 'access key is 43 base64url chars';
};

subtest 'dates' => sub {
    is rfc3339( '2026-12-08', '17:45:00', -21600 ), '2026-12-08T17:45:00-06:00';
    is rfc3339( '2026-12-08', '17:45:00', 19800 ),  '2026-12-08T17:45:00+05:30';
    is_deeply parse_rfc3339('2026-12-09T09:12:31-06:00'),
        { year => 2026, month => 12, day => '09', hour => '09', minute => 12, second => 31, tz => '-0600' };
    is parse_rfc3339('2026-12-09T09:12:31Z')->{tz}, 'UTC';
    ok !parse_rfc3339('2026-12-09 09:12:31'), 'space separator rejected';
    is add_days_ymd( '2026-12-09', 14 ), '2026-12-23';
    is add_days_ymd( '2026-12-25', 14 ), '2027-01-08', 'crosses year';
    is add_days_ymd( '2028-02-28', 1 ),  '2028-02-29', 'leap day';
    is add_days_ymd( '2026-03-01', -1 ), '2026-02-28';
    is money(3.5), '3.50';
};

subtest 'compression round trip' => sub {
    my $doc   = { format => 'kohaplus-transactions', hello => "caf\x{e9}" };
    my $bytes = gzip_bytes( to_json_bytes($doc) );
    ok is_gzip($bytes), 'gzip magic';
    my ( $kind, $back ) = decode_file($bytes);
    is $kind, 'json';
    is_deeply $back, $doc, 'unicode survives';

    my ( $k2, $plain ) = decode_file( to_json_bytes($doc) );
    is $k2, 'json', 'uncompressed JSON accepted too';

    my ( $k3, $ex ) = decode_file( slurp("$examples/CPL-2026-12-08.kohaplus.json.gz") );
    is $ex->{format}, 'kohaplus-export', 'reads the example export';

    eval { decode_file('hello world') };
    like $@, qr/not a KohaPlus/, 'rejects other files';
};

subtest 'transactions file checks' => sub {
    my $doc = JSON->new->decode( slurp("$examples/transactions.example.kohaplus-tx.json") );
    is_deeply [ check_transactions_doc($doc) ], [], 'example is valid';

    my $export = JSON->new->decode( slurp("$examples/export.example.kohaplus.json") );
    like( ( check_transactions_doc($export) )[0], qr/export file/, 'explains an export uploaded by mistake' );

    my %bad = %$doc;
    $bad{version} = 2;
    like join( ' ', check_transactions_doc( \%bad ) ), qr/newer version/;

    my @tx = map { {%$_} } @{ $doc->{transactions} };
    delete $tx[1]{due_date};
    $tx[3]{amount} = '0.00';
    my @e = check_transactions_doc( { %$doc, transactions => \@tx } );
    ok( ( grep { /Transaction 2 has no valid due date/ } @e ), 'missing due date' );
    ok( ( grep { /Transaction 4 has no valid amount/ } @e ),  'zero payment' );
};

subtest 'koc conversion' => sub {
    my $koc = join "\n",
        "Version=1.0\tGenerator=kocQt4\tGeneratorVersion=0.2",
        "2026-12-09 09:12:31 120\tissue\t21000000012345\t31000000111111",
        "2026-12-09 09:15:00 000\treturn\t31000000222222",
        "2026-12-09 09:20:00 000\tpayment\t21000000067890\t3.5",
        "2026-12-09 09:21:00 000\trenew\t1\t2",
        "";
    my ( $kind, $text ) = decode_file($koc);
    is $kind, 'koc';
    my ( $tx, $bad ) = parse_koc( $text, offset_seconds => -21600, loan_days => 14 );
    is scalar @$tx, 3, 'three usable lines';
    is_deeply $bad, ["Line 5: unknown action 'renew'."];
    is $tx->[0]{type}, 'checkout';
    is $tx->[0]{due_date}, '2026-12-23';
    is $tx->[0]{at}, '2026-12-09T09:12:31-06:00';
    is $tx->[2]{amount}, '3.50';
    my ($again) = parse_koc( $text, offset_seconds => -21600 );
    is $again->[0]{id}, $tx->[0]{id}, 'ids are stable, so re-imports are skipped';
    is_deeply [ check_transactions_doc( {
        format => 'kohaplus-transactions', version => 1, serial => new_serial(),
        workstation => { name => 'koc' }, transactions => $tx } ) ], [], 'converted lines pass the checks';
};

subtest 'merging workstations' => sub {
    my $a = { id => uuid_v4(), type => 'return', at => '2026-12-09T10:00:00-06:00', barcode => 'A' };
    my $b = { id => uuid_v4(), type => 'return', at => '2026-12-09T15:30:00Z', barcode => 'B' };    # 09:30 Chicago
    my $c = { id => uuid_v4(), type => 'return', at => '2026-12-09T09:45:00-06:00', barcode => 'C' };
    my ( $m, $d ) = merge_transactions(
        [ { workstation => 'Desk 1', transactions => [ $a, $b ] },
          { workstation => 'Desk 2', transactions => [ $c, $a ] } ],
        { $c->{id} => 1 },
    );
    is $d, 2, 'one seen before, one repeated across files';
    is_deeply [ map { $_->{barcode} } @$m ], [ 'B', 'A' ], 'sorted by real time across offsets';
    is $m->[0]{workstation}, 'Desk 1';
};

subtest 'item status' => sub {
    is item_status(), 'available';
    is item_status( onloan_to => '21000' ), 'checked_out';
    is item_status( withdrawn => 1, onloan_to => 'x' ), 'withdrawn';
    is item_status( waiting_for => '21000' ), 'on_hold_shelf';
    is item_status( notforloan => -1 ), 'available', 'negative notforloan (on order) is loanable offline';
    is item_status( notforloan => 1 ), 'not_for_loan';
};

done_testing;
