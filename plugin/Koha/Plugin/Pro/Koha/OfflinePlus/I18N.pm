package Koha::Plugin::Pro::Koha::OfflinePlus::I18N;

# Translations for the plugin's pages, messages and the weekly email.
#
# Strings live in i18n/<lang>.json next to this file, one flat object of key => text per
# language. en.json is the full set; every other file may leave keys out, and a missing or
# empty key falls back to English. "{name}" in a string is a placeholder.
#
# Picking a language follows the KohaAdvent "translate your plugin" idea (Koha hands each
# plugin template the staff user's LANG, e.g. "es-ES"), with two extras: "es-ES" falls back
# to "es.json" when there is no "es-es.json", and English fills any gaps key by key.
#
# No Koha dependencies, so this module is unit tested in t/i18n.t.

use Modern::Perl;
use File::Basename qw(dirname);
use File::Spec;
use JSON ();

our $DIR = File::Spec->catdir( dirname( File::Spec->rel2abs(__FILE__) ), 'i18n' );
my %CACHE;

sub _file {
    my ($code) = @_;
    return undef unless $code =~ /^[a-z]{2,3}(?:-[a-z0-9]{2,8})*$/;
    return $CACHE{$code} if exists $CACHE{$code};
    my $path = File::Spec->catfile( $DIR, "$code.json" );
    my $doc;
    if ( -f $path && open my $fh, '<:raw', $path ) {
        local $/;
        $doc = eval { JSON->new->utf8->decode( scalar <$fh> ) };
        warn "OfflinePlus: cannot read $path: $@" if $@;
    }
    return $CACHE{$code} = ref $doc eq 'HASH' ? $doc : undef;
}

# The catalogue code to use for a Koha language tag: "fr-CA" -> "fr-ca" if shipped, else "fr",
# else "en".
sub resolve {
    my ($lang) = @_;
    my $l = lc( $lang // '' );
    $l =~ s/_/-/g;
    my @try = ($l);
    while ( $l =~ s/-[^-]*$// ) { push @try, $l }
    for my $code (@try) {
        return $code if length $code && $code ne 'en' && _file($code);
    }
    return 'en';
}

sub new {
    my ( $class, $lang ) = @_;
    my $code = resolve($lang);
    my %t = %{ _file('en') || {} };
    if ( $code ne 'en' ) {
        my $over = _file($code);
        for my $k ( keys %$over ) {
            $t{$k} = $over->{$k} if defined $over->{$k} && !ref $over->{$k} && length $over->{$k};
        }
    }
    return bless { code => $code, t => \%t }, $class;
}

sub code  { $_[0]{code} }
sub table { $_[0]{t} }

# The language's own name, for menus.
sub name { $_[0]{t}{_language} // $_[0]{code} }

# Right-to-left languages need dir="rtl"; none ship yet, but the catalogue can say so.
sub dir { ( $_[0]{t}{_dir} // 'ltr' ) eq 'rtl' ? 'rtl' : 'ltr' }

# Accepts both t('key', a => 1) from Perl and t('key', { a => 1 }) from Template Toolkit,
# which passes named arguments as one trailing hashref.
sub _vars { @_ == 1 && ref $_[0] eq 'HASH' ? %{ $_[0] } : @_ }

sub _fill {
    my ( $s, $v ) = @_;
    $s =~ s{\{(\w+)\}}{exists $v->{$1} ? ( $v->{$1} // '' ) : "{$1}"}ge;
    return $s;
}

# Plain text. Escape it in templates with | html.
sub t {
    my ( $self, $key, @rest ) = @_;
    my %v = _vars(@rest);
    return _fill( $self->{t}{$key} // $key, \%v );
}

# For templates: the translation is HTML-escaped, the placeholder values are inserted as-is,
# so they can be links or <code> built (and escaped) in the template.
sub html {
    my ( $self, $key, @rest ) = @_;
    my %v = _vars(@rest);
    return _fill( _escape( $self->{t}{$key} // $key ), \%v );
}

sub _escape {
    my $s = shift;
    $s =~ s/&/&amp;/g;
    $s =~ s/</&lt;/g;
    $s =~ s/>/&gt;/g;
    $s =~ s/"/&quot;/g;
    $s =~ s/'/&#39;/g;
    return $s;
}

# Every shipped language as [ { code, name } ], English first, then by code.
sub languages {
    opendir my $dh, $DIR or return [ { code => 'en', name => 'English' } ];
    my @codes = sort map { /^(.+)\.json$/ ? $1 : () } readdir $dh;
    closedir $dh;
    my @list;
    for my $code ( 'en', grep { $_ ne 'en' } @codes ) {
        my $f = _file($code) or next;
        push @list, { code => $code, name => $f->{_language} // $code };
    }
    return \@list;
}

1;
