package Koha::Plugin::Pro::Koha::OfflinePlus;

use Modern::Perl;
use base qw(Koha::Plugins::Base);

use C4::Context;
use JSON qw(decode_json encode_json);
use Koha::DateUtils qw(dt_from_string);
use Koha::Email;
use Koha::Libraries;

use Koha::Plugin::Pro::Koha::OfflinePlus::Export;
use Koha::Plugin::Pro::Koha::OfflinePlus::Import;
use Koha::Plugin::Pro::Koha::OfflinePlus::Format qw(new_serial);

our $VERSION = '0.1.0';

our $metadata = {
    name            => 'Koha OfflinePlus',
    author          => 'Koha OfflinePlus contributors',
    date_authored   => '2026-12-09',
    date_updated    => '2026-12-09',
    minimum_version => '24.05.00.000',
    maximum_version => undef,
    version         => $VERSION,
    description     => 'Offline circulation made simple: export a branch for the OfflinePlus web app, '
        . 'import what staff did offline, and email a fresh export every week.',
};

my @WEEKDAYS = qw(Monday Tuesday Wednesday Thursday Friday Saturday Sunday);

sub new {
    my ( $class, $args ) = @_;
    $args->{metadata} = $metadata;
    $args->{metadata}->{class} = $class;
    return $class->SUPER::new($args);
}

# ---------------------------------------------------------------- tool page

sub tool {
    my ( $self, $args ) = @_;
    my $cgi = $self->{cgi};
    my $op  = $cgi->param('op') // '';
    my $branchcode = $cgi->param('branchcode') // '';

    if ( $op eq 'cud-export' && $branchcode ) {
        my $export = eval { Koha::Plugin::Pro::Koha::OfflinePlus::Export::build( plugin => $self, branchcode => $branchcode ) };
        return $self->_tool_page( error => "The export failed: $@", branchcode => $branchcode ) unless $export;
        $self->_log( $branchcode, 'download', undef, $export );
        print $cgi->header(
            -type       => 'application/gzip',
            -attachment => $export->{filename},
            -charset    => '',
        );
        binmode STDOUT;
        print $export->{bytes};
        return;
    }

    if ( $op eq 'cud-import' && $branchcode ) {
        my @files;
        my @names = $cgi->multi_param('files');
        my @fhs   = $cgi->upload('files');
        for my $i ( 0 .. $#fhs ) {
            my $fh = $fhs[$i] or next;
            binmode $fh;
            local $/;
            push @files, { name => "$names[$i]", bytes => scalar <$fh> };
        }
        return $self->_tool_page( error => 'Choose at least one file to import.', branchcode => $branchcode ) unless @files;
        my $report = Koha::Plugin::Pro::Koha::OfflinePlus::Import::run(
            plugin        => $self,
            branchcode    => $branchcode,
            files         => \@files,
            koc_loan_days => $self->retrieve_data('koc_loan_days') || 14,
        );
        return $self->_tool_page( report => $report, branchcode => $branchcode );
    }

    return $self->_tool_page( branchcode => $branchcode );
}

sub _tool_page {
    my ( $self, %vars ) = @_;
    my $template = $self->get_template( { file => 'tool.tt' } );
    my %serials  = map { $_->{branchcode} => $_ } @{ $self->_branch_rows };
    $template->param(
        %vars,
        libraries => [ Koha::Libraries->search( {}, { order_by => 'branchname' } )->as_list ],
        serials   => \%serials,
        web_url   => $self->retrieve_data('web_url') // '',
        version   => $VERSION,
    );
    $self->output_html( $template->output );
}

# ---------------------------------------------------------------- configuration

sub configure {
    my ( $self, $args ) = @_;
    my $cgi = $self->{cgi};

    if ( ( $cgi->param('op') // '' ) eq 'cud-save' ) {
        my @schedules;
        for my $lib ( Koha::Libraries->search->as_list ) {
            my $code   = $lib->branchcode;
            my $emails = $cgi->param("emails_$code") // '';
            my @list   = grep { /^[^@\s,;]+@[^@\s,;]+\.[^@\s,;]+$/ } split /[\s,;]+/, $emails;
            next unless @list;
            my $day = $cgi->param("weekday_$code") // 1;
            $day = 1 unless $day =~ /^[1-7]$/;
            push @schedules, { branchcode => $code, emails => \@list, weekday => 0 + $day };
        }
        my $loan = $cgi->param('koc_loan_days') // 14;
        $self->store_data( {
            schedules     => encode_json( \@schedules ),
            web_url       => scalar( $cgi->param('web_url') ) // '',
            koc_loan_days => ( $loan =~ /^\d+$/ && $loan > 0 ? $loan : 14 ),
        } );
        if ( ( $cgi->param('send_now') // '' ) =~ /^(\w+)$/ ) {
            my $code = $1;
            my ($s) = grep { $_->{branchcode} eq $code } @schedules;
            my $ok  = $s ? eval { $self->_email_export($s); 1 } : 0;
            return $self->_configure_page( saved => 1, sent => $ok ? $code : undef, send_error => $ok ? undef : ( $@ || 'Add an email address first.' ) );
        }
        return $self->_configure_page( saved => 1 );
    }
    return $self->_configure_page;
}

sub _configure_page {
    my ( $self, %vars ) = @_;
    my $template  = $self->get_template( { file => 'configure.tt' } );
    my %schedules = map { $_->{branchcode} => $_ } @{ $self->_schedules };
    my $dbh       = C4::Context->dbh;
    my $log       = $dbh->selectall_arrayref(
        'SELECT * FROM ' . $self->get_qualified_table_name('log') . ' ORDER BY id DESC LIMIT 20',
        { Slice => {} } );
    $template->param(
        %vars,
        libraries     => [ Koha::Libraries->search( {}, { order_by => 'branchname' } )->as_list ],
        schedules     => \%schedules,
        weekdays      => [ map { { value => $_ + 1, name => $WEEKDAYS[$_] } } 0 .. 6 ],
        web_url       => $self->retrieve_data('web_url') // '',
        koc_loan_days => $self->retrieve_data('koc_loan_days') || 14,
        log           => $log,
    );
    $self->output_html( $template->output );
}

sub _schedules {
    my ($self) = @_;
    my $raw = $self->retrieve_data('schedules') or return [];
    return eval { decode_json($raw) } || [];
}

# ---------------------------------------------------------------- weekly email

# Run every night by misc/cronjobs/plugins_nightly.pl, which is in Koha's standard crontab.
sub cronjob_nightly {
    my ($self) = @_;
    my $today = dt_from_string()->day_of_week;    # 1 = Monday
    for my $s ( @{ $self->_schedules } ) {
        next unless $s->{weekday} == $today;
        eval { $self->_email_export($s); 1 } or warn "OfflinePlus: weekly export for $s->{branchcode} failed: $@";
    }
}

sub _email_export {
    my ( $self, $s ) = @_;
    my $export  = Koha::Plugin::Pro::Koha::OfflinePlus::Export::build( plugin => $self, branchcode => $s->{branchcode} );
    my $branch  = $export->{doc}{branch}{name};
    my $web_url = $self->retrieve_data('web_url') || 'the Koha OfflinePlus web app';
    my $expires = substr( $export->{expires_at}, 0, 10 );

    my $email = Koha::Email->create( {
        to      => join( ',', @{ $s->{emails} } ),
        from    => C4::Context->preference('KohaAdminEmailAddress'),
        subject => "Koha OfflinePlus file for $branch",
        text_body => <<"END",
Here is this week's Koha OfflinePlus file for $branch.

Keep it somewhere staff can find it. If Koha goes down, open $web_url
and drop the attached file onto the page to start circulating offline.

The file lists $export->{doc}{counts}{patrons} patrons and $export->{doc}{counts}{items} items.
Once loaded, the web server keeps the data until $expires.

This file contains patron names and card numbers. Please do not forward it.
END
    } );
    $email->attach(
        $export->{bytes},
        content_type => 'application/gzip',
        encoding     => 'base64',
        filename     => $export->{filename},
        disposition  => 'attachment',
    );
    my $library = Koha::Libraries->find( $s->{branchcode} );
    $email->send_or_die( { transport => $library->smtp_server->transport } );
    $self->_log( $s->{branchcode}, 'email', join( ', ', @{ $s->{emails} } ), $export );
}

# ---------------------------------------------------------------- serials and bookkeeping

sub serial_for {
    my ( $self, $branchcode ) = @_;
    my $dbh   = C4::Context->dbh;
    my $table = $self->get_qualified_table_name('branches');
    my ($serial) = $dbh->selectrow_array( "SELECT serial FROM $table WHERE branchcode = ?", undef, $branchcode );
    return $serial if $serial;
    $dbh->do( "INSERT IGNORE INTO $table (branchcode, serial, created_on) VALUES (?, ?, NOW())", undef, $branchcode, new_serial() );
    ($serial) = $dbh->selectrow_array( "SELECT serial FROM $table WHERE branchcode = ?", undef, $branchcode );
    return $serial;
}

sub _branch_rows {
    my ($self) = @_;
    return C4::Context->dbh->selectall_arrayref(
        'SELECT * FROM ' . $self->get_qualified_table_name('branches'), { Slice => {} } );
}

# Ids already applied or deliberately skipped. Failed ones may be retried.
sub processed_ids {
    my ( $self, $ids ) = @_;
    return {} unless @$ids;
    my $dbh   = C4::Context->dbh;
    my $table = $self->get_qualified_table_name('processed');
    my %seen;
    while ( my @chunk = splice @$ids, 0, 500 ) {
        my $rows = $dbh->selectcol_arrayref(
            "SELECT id FROM $table WHERE status <> 'failed' AND id IN (" . join( ',', ('?') x @chunk ) . ')',
            undef, @chunk );
        $seen{$_} = 1 for @$rows;
    }
    return \%seen;
}

sub record_processed {
    my ( $self, $t, $serial, $status, $message ) = @_;
    my $table = $self->get_qualified_table_name('processed');
    C4::Context->dbh->do( qq{
        INSERT INTO $table (id, serial, workstation, type, cardnumber, barcode, txn_at, status, message, processed_on)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, NOW())
        ON DUPLICATE KEY UPDATE status = VALUES(status), message = VALUES(message), processed_on = NOW()
    }, undef, $t->{id}, $serial, substr( $t->{workstation} // '', 0, 120 ), $t->{type},
        $t->{cardnumber}, $t->{barcode}, $t->{at}, $status, $message );
}

sub _log {
    my ( $self, $branchcode, $action, $recipients, $export ) = @_;
    my $table = $self->get_qualified_table_name('log');
    C4::Context->dbh->do(
        "INSERT INTO $table (branchcode, action, recipients, export_id, patrons, items, created_on) VALUES (?, ?, ?, ?, ?, ?, NOW())",
        undef, $branchcode, $action, $recipients, $export->{doc}{export_id},
        $export->{doc}{counts}{patrons}, $export->{doc}{counts}{items} );
}

# ---------------------------------------------------------------- install / upgrade / uninstall

sub install {
    my ( $self, $args ) = @_;
    my $dbh = C4::Context->dbh;
    my $branches  = $self->get_qualified_table_name('branches');
    my $processed = $self->get_qualified_table_name('processed');
    my $log       = $self->get_qualified_table_name('log');

    $dbh->do(qq{
        CREATE TABLE IF NOT EXISTS $branches (
            branchcode VARCHAR(10) NOT NULL PRIMARY KEY,
            serial VARCHAR(40) NOT NULL UNIQUE,
            created_on DATETIME NOT NULL
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
    });
    $dbh->do(qq{
        CREATE TABLE IF NOT EXISTS $processed (
            id CHAR(36) NOT NULL PRIMARY KEY,
            serial VARCHAR(40) NOT NULL,
            workstation VARCHAR(120),
            type VARCHAR(10) NOT NULL,
            cardnumber VARCHAR(32),
            barcode VARCHAR(32),
            txn_at VARCHAR(40),
            status VARCHAR(10) NOT NULL,
            message TEXT,
            processed_on DATETIME NOT NULL,
            KEY serial_idx (serial)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
    });
    $dbh->do(qq{
        CREATE TABLE IF NOT EXISTS $log (
            id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
            branchcode VARCHAR(10) NOT NULL,
            action VARCHAR(10) NOT NULL,
            recipients TEXT,
            export_id CHAR(36),
            patrons INT,
            items INT,
            created_on DATETIME NOT NULL
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
    });
    $self->store_data( { koc_loan_days => 14 } ) unless $self->retrieve_data('koc_loan_days');
    return 1;
}

sub upgrade { return 1 }

# Serials are kept on purpose: re-installing must not change a branch's serial.
sub uninstall {
    my ( $self, $args ) = @_;
    my $dbh = C4::Context->dbh;
    $dbh->do( 'DROP TABLE IF EXISTS ' . $self->get_qualified_table_name($_) ) for qw(processed log);
    return 1;
}

1;
