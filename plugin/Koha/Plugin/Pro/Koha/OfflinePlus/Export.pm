package Koha::Plugin::Pro::Koha::OfflinePlus::Export;

# Builds the KohaPlus export document for one branch (docs/format.md).

use Modern::Perl;
use C4::Context;
use Koha;
use Koha::AuthorisedValues;
use Koha::DateUtils qw(dt_from_string);
use Koha::Libraries;

use Koha::Plugin::Pro::Koha::OfflinePlus::Format qw(
    uuid_v4 new_access_key rfc3339 money item_status to_json_bytes gzip_bytes
);

# How long an export stays valid, in days: the library's setting, within these bounds.
our $EXPIRY_DAYS     = 7;
our $MAX_EXPIRY_DAYS = 30;

sub expiry_days {
    my ($days) = @_;
    return $EXPIRY_DAYS unless defined $days && $days =~ /^\d+$/ && $days > 0;
    return $days > $MAX_EXPIRY_DAYS ? $MAX_EXPIRY_DAYS : 0 + $days;
}

# Returns { doc => \%doc, bytes => gzip, filename => ..., access_key => ... }.
sub build {
    my (%args)     = @_;
    my $plugin     = $args{plugin};
    my $branchcode = $args{branchcode};

    my $library = Koha::Libraries->find($branchcode) or die "Unknown branch $branchcode\n";
    my $serial  = $plugin->serial_for($branchcode);
    my $dbh     = C4::Context->dbh;

    my $now     = dt_from_string();
    my $expires = $now->clone->add( days => expiry_days( $args{expiry_days} ) );
    my $ts      = sub { my $dt = shift; rfc3339( $dt->ymd, $dt->hms, $dt->offset ) };

    my $fine_limit = C4::Context->preference('noissuescharge');

    # Patrons whose home branch is this branch.
    my %checkouts = map { $_->[0] => $_->[1] } @{ $dbh->selectall_arrayref( q{
        SELECT i.borrowernumber, COUNT(*) FROM issues i
        JOIN borrowers b ON b.borrowernumber = i.borrowernumber
        WHERE b.branchcode = ? GROUP BY i.borrowernumber
    }, undef, $branchcode ) };

    my %charges;
    my $ch = $dbh->selectall_arrayref( q{
        SELECT a.accountlines_id, a.borrowernumber, a.debit_type_code, a.description,
               DATE(a.date) AS date, a.amountoutstanding, it.barcode
        FROM accountlines a
        JOIN borrowers b ON b.borrowernumber = a.borrowernumber
        LEFT JOIN items it ON it.itemnumber = a.itemnumber
        WHERE b.branchcode = ? AND a.debit_type_code IS NOT NULL AND a.amountoutstanding > 0
        ORDER BY a.date
    }, { Slice => {} }, $branchcode );
    for my $c (@$ch) {
        push @{ $charges{ $c->{borrowernumber} } }, {
            id                 => 0 + $c->{accountlines_id},
            type               => $c->{debit_type_code},
            description        => $c->{description} // $c->{debit_type_code},
            date               => $c->{date},
            amount_outstanding => money( $c->{amountoutstanding} ),
            barcode            => $c->{barcode},
        };
    }

    my $today = $now->ymd;
    my @patrons;
    my $pr = $dbh->selectall_arrayref( q{
        SELECT borrowernumber, cardnumber, surname, firstname, categorycode, branchcode,
               dateexpiry, debarred, lost, gonenoaddress
        FROM borrowers
        WHERE branchcode = ? AND cardnumber IS NOT NULL AND cardnumber <> ''
        ORDER BY surname, firstname
    }, { Slice => {} }, $branchcode );
    for my $p (@$pr) {
        my $list  = $charges{ $p->{borrowernumber} } || [];
        my $total = 0;
        $total += $_->{amount_outstanding} for @$list;
        my @blocks;
        push @blocks, 'expired'          if $p->{dateexpiry} && $p->{dateexpiry} lt $today;
        push @blocks, 'debarred'         if $p->{debarred} && $p->{debarred} ge $today;
        push @blocks, 'lost_card'        if $p->{lost};
        push @blocks, 'gone_no_address'  if $p->{gonenoaddress};
        push @blocks, 'fines_over_limit' if defined $fine_limit && length $fine_limit && $total > $fine_limit;
        push @patrons, {
            cardnumber      => $p->{cardnumber},
            borrowernumber  => 0 + $p->{borrowernumber},
            display_name    => join( ', ', grep { defined && length } $p->{surname}, $p->{firstname} ),
            category        => $p->{categorycode},
            home_branch     => $p->{branchcode},
            expiry_date     => $p->{dateexpiry},
            blocks          => \@blocks,
            fines_total     => money($total),
            charges         => $list,
            checkouts_count => 0 + ( $checkouts{ $p->{borrowernumber} } // 0 ),
        };
    }

    # Items that belong to or are sitting at this branch.
    my %waiting = map { $_->[0] => $_->[1] } @{ $dbh->selectall_arrayref( q{
        SELECT r.itemnumber, b.cardnumber FROM reserves r
        JOIN borrowers b ON b.borrowernumber = r.borrowernumber
        WHERE r.found = 'W' AND r.itemnumber IS NOT NULL
    } ) };
    my %transit = map { $_->[0] => 1 } @{ $dbh->selectall_arrayref( q{
        SELECT itemnumber FROM branchtransfers
        WHERE datearrived IS NULL AND datecancelled IS NULL AND datesent IS NOT NULL
    } ) };

    my @items;
    my $ir = $dbh->selectall_arrayref( q{
        SELECT i.itemnumber, i.barcode, i.biblionumber, b.title, b.author, i.itemcallnumber,
               COALESCE(i.itype, bi.itemtype) AS itype, i.itemlost, i.withdrawn, i.damaged,
               i.notforloan, DATE(iss.date_due) AS date_due, ob.cardnumber AS onloan_to
        FROM items i
        JOIN biblio b ON b.biblionumber = i.biblionumber
        JOIN biblioitems bi ON bi.biblionumber = i.biblionumber
        LEFT JOIN issues iss ON iss.itemnumber = i.itemnumber
        LEFT JOIN borrowers ob ON ob.borrowernumber = iss.borrowernumber
        WHERE (i.homebranch = ? OR i.holdingbranch = ?) AND i.barcode IS NOT NULL AND i.barcode <> ''
    }, { Slice => {} }, $branchcode, $branchcode );
    for my $i (@$ir) {
        my $status = item_status(
            %$i,
            waiting_for => $waiting{ $i->{itemnumber} },
            in_transit  => $transit{ $i->{itemnumber} },
        );
        push @items, {
            barcode        => $i->{barcode},
            itemnumber     => 0 + $i->{itemnumber},
            biblionumber   => 0 + $i->{biblionumber},
            title          => $i->{title} // '',
            author         => $i->{author},
            call_number    => $i->{itemcallnumber},
            item_type      => $i->{itype} // '',
            status         => $status,
            checked_out_to => $i->{onloan_to},
            due_date       => $i->{date_due},
            hold_for       => $waiting{ $i->{itemnumber} },
        };
    }

    my @payment_types = map { { code => $_->authorised_value, description => $_->lib } }
        Koha::AuthorisedValues->search( { category => 'PAYMENT_TYPE' }, { order_by => 'lib' } )->as_list;
    @payment_types = ( { code => 'CASH', description => 'Cash' } ) unless @payment_types;

    my $access_key = new_access_key();
    my $currency   = _currency();
    my %doc = (
        format       => 'kohaplus-export',
        version      => 1,
        serial       => $serial,
        access_key   => $access_key,
        export_id    => uuid_v4(),
        created_at   => $ts->($now),
        expires_at   => $ts->($expires),
        generator    => { name => 'Koha OfflinePlus plugin', version => $plugin->get_metadata->{version}, koha_version => Koha::version() },
        library_name => C4::Context->preference('LibraryName') // $library->branchname,
        branch       => { code => $branchcode, name => $library->branchname },
        timezone     => C4::Context->tz->name,
        ( $currency ? ( currency => $currency ) : () ),
        payment_types => \@payment_types,
        patrons      => \@patrons,
        items        => \@items,
        counts       => { patrons => scalar @patrons, items => scalar @items },
    );

    my $filename = sprintf '%s-%s.kohaplus.json.gz', $branchcode, $now->ymd;
    $filename =~ s/[^A-Za-z0-9._-]/_/g;
    return {
        doc        => \%doc,
        bytes      => gzip_bytes( to_json_bytes( \%doc ) ),
        filename   => $filename,
        access_key => $access_key,
        expires_at => $doc{expires_at},
    };
}

# The ISO 4217 code of Koha's active currency (Administration › Currencies and exchange rates),
# so offline apps show money as £, € or $. Undef when none is set or the code isn't ISO.
sub _currency {
    my $c = eval { require Koha::Acquisition::Currencies; Koha::Acquisition::Currencies->get_active } or return undef;
    for my $code ( $c->isocode, $c->currency ) {
        return uc $code if defined $code && $code =~ /^[A-Za-z]{3}$/;
    }
    return undef;
}

1;
