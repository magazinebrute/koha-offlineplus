package Koha::Plugin::Pro::Koha::OfflinePlus::Import;

# Replays KohaPlus transactions (and Koha .koc files) through Koha's circulation.
# See "How the plugin applies a transactions file" in docs/format.md.

use Modern::Perl;
use C4::Context;
use C4::Circulation qw(AddIssue AddReturn AddRenewal);
use DateTime;
use Koha::Account::Lines;
use Koha::Checkouts;
use Koha::Database;
use Koha::DateUtils qw(dt_from_string);
use Koha::Items;
use Koha::Patrons;

use Koha::Plugin::Pro::Koha::OfflinePlus::Format qw(
    decode_file check_transactions_doc parse_koc merge_transactions parse_rfc3339
);

# files: [ { name => 'x.json', bytes => '...' }, ... ]
# branchcode: the branch picked in the dropdown (used for .koc files, checked against serials).
# Returns a report hashref for the template.
sub run {
    my (%args)     = @_;
    my $plugin     = $args{plugin};
    my $branchcode = $args{branchcode};
    my $loan_days  = $args{koc_loan_days} || 14;

    my $serial = $plugin->serial_for($branchcode);
    my ( @batches, @file_errors );

    for my $f ( @{ $args{files} } ) {
        my ( $kind, $payload ) = eval { decode_file( $f->{bytes} ) };
        if ( my $e = $@ ) { push @file_errors, { file => $f->{name}, errors => [$e] }; next }

        if ( $kind eq 'koc' ) {
            my $offset = DateTime->now( time_zone => C4::Context->tz )->offset;
            my ( $tx, $bad ) = parse_koc( $payload, offset_seconds => $offset, loan_days => $loan_days );
            push @file_errors, { file => $f->{name}, errors => $bad } if @$bad;
            push @batches, { workstation => "$f->{name} (.koc)", transactions => $tx, file => $f->{name} };
            next;
        }

        my @errs = check_transactions_doc($payload);
        if ( !@errs && $payload->{serial} ne $serial ) {
            push @errs, sprintf 'This file belongs to %s, not the branch you selected.',
                ( $payload->{branch}{name} // 'another branch' );
        }
        if (@errs) { push @file_errors, { file => $f->{name}, errors => \@errs }; next }
        push @batches, {
            workstation  => $payload->{workstation}{name},
            transactions => $payload->{transactions},
            file         => $f->{name},
        };
    }

    my $seen = $plugin->processed_ids( [ map { $_->{id} } map { @{ $_->{transactions} } } @batches ] );
    my ( $merged, $dupes ) = merge_transactions( \@batches, $seen );

    my $userenv = C4::Context->userenv;
    local $userenv->{branch} = $branchcode if $userenv;

    my %issued_here;    # barcode => cardnumber, for checkouts made by this import
    my %by_ws;
    for my $t (@$merged) {
        my ( $status, $message ) = _apply( $t, $branchcode, \%issued_here );
        $plugin->record_processed( $t, $serial, $status, $message );
        my $ws = $by_ws{ $t->{workstation} } //= { name => $t->{workstation}, applied => 0, failed => 0, skipped => 0, problems => [] };
        $ws->{$status}++;
        push @{ $ws->{problems} }, { %$t, status => $status, message => $message } if $status ne 'applied';
    }

    return {
        files        => scalar @{ $args{files} },
        file_errors  => \@file_errors,
        duplicates   => $dupes,
        workstations => [ sort { $a->{name} cmp $b->{name} } values %by_ws ],
        total        => scalar @$merged,
    };
}

sub _apply {
    my ( $t, $branchcode, $issued_here ) = @_;
    my ( $status, $message ) = ( 'applied', undef );
    eval {
        Koha::Database->schema->txn_do( sub {
            ( $status, $message ) = _apply_one( $t, $branchcode, $issued_here );
        } );
        1;
    } or do {
        my $e = "$@";
        $e =~ s/ at \S+ line \d+.*//s;
        ( $status, $message ) = ( 'failed', "Koha refused this: $e" );
    };
    return ( $status, $message );
}

sub _apply_one {
    my ( $t, $branchcode, $issued_here ) = @_;
    my $at = _dt( $t->{at} );

    if ( $t->{type} eq 'return' ) {
        my $item = Koha::Items->search( { barcode => $t->{barcode} } )->next
            or return ( 'failed', "No item with barcode $t->{barcode}." );
        my ( $done, $msgs ) = AddReturn( $t->{barcode}, $branchcode, undef, $at );
        delete $issued_here->{ $t->{barcode} };
        return ( 'applied', $msgs && $msgs->{NotIssued} ? 'Item was not checked out in Koha.' : undef );
    }

    my $patron = Koha::Patrons->search( { cardnumber => $t->{cardnumber} } )->next
        or return ( 'failed', "No patron with card number $t->{cardnumber}." );

    if ( $t->{type} eq 'payment' ) {
        my @lines;
        if ( ref $t->{charge_ids} eq 'ARRAY' && @{ $t->{charge_ids} } ) {
            @lines = Koha::Account::Lines->search( {
                accountlines_id   => { -in => $t->{charge_ids} },
                borrowernumber    => $patron->borrowernumber,
                amountoutstanding => { '>' => 0 },
            } )->as_list;
        }
        $patron->account->pay( {
            amount       => $t->{amount},
            type         => 'PAYMENT',
            payment_type => $t->{payment_type},
            note         => $t->{note},
            library_id   => $branchcode,
            interface    => 'intranet',
            ( @lines ? ( lines => \@lines ) : () ),
        } );
        return ( 'applied', undef );
    }

    my $item = Koha::Items->search( { barcode => $t->{barcode} } )->next
        or return ( 'failed', "No item with barcode $t->{barcode}." );
    my $due = dt_from_string( "$t->{due_date} 23:59:00", 'sql' );

    if ( $t->{type} eq 'renew' ) {
        my $checkout = Koha::Checkouts->search( { itemnumber => $item->itemnumber } )->next;
        return ( 'failed', 'Item is not checked out, so it cannot be renewed.' ) unless $checkout;
        return ( 'failed', 'Item is checked out to a different patron.' )
            unless $checkout->borrowernumber == $patron->borrowernumber;
        _renew( $patron, $item, $branchcode, $due, $at );
        return ( 'applied', undef );
    }

    # checkout
    my $current = Koha::Checkouts->search( { itemnumber => $item->itemnumber } )->next;
    if ($current) {
        if ( $current->borrowernumber == $patron->borrowernumber ) {
            return ( 'skipped', 'Already checked out to this patron.' );
        }
        if ( my $other = $issued_here->{ $t->{barcode} } ) {
            return ( 'failed', "Conflict: also checked out offline to card $other with no return in between. Check the item and fix it by hand." );
        }
        AddReturn( $t->{barcode}, $branchcode, undef, $at );
    }
    my @notes;
    push @notes, 'Item was marked lost in Koha.'      if $item->itemlost;
    push @notes, 'Item was marked withdrawn in Koha.' if $item->withdrawn;
    push @notes, 'Checked out offline despite a warning: ' . join( ', ', @{ $t->{warnings} } ) . '.'
        if $t->{override} && ref $t->{warnings} eq 'ARRAY' && @{ $t->{warnings} };
    AddIssue( $patron, $t->{barcode}, $due, undef, $at );
    $issued_here->{ $t->{barcode} } = $t->{cardnumber};
    return ( 'applied', @notes ? join( ' ', @notes ) : undef );
}

sub _renew {
    my ( $patron, $item, $branchcode, $due, $at ) = @_;
    AddRenewal( {
        borrowernumber  => $patron->borrowernumber,
        itemnumber      => $item->itemnumber,
        branch          => $branchcode,
        datedue         => $due,
        lastreneweddate => $at,
        seen            => 1,
    } );
}

sub _dt {
    my $p  = parse_rfc3339(shift);
    my $tz = delete $p->{tz};
    return DateTime->new( %$p, time_zone => $tz )->set_time_zone( C4::Context->tz );
}

1;
