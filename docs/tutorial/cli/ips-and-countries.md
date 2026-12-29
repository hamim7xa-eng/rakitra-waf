# IPs and countries in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

Deny a visitor, allow your office, or limit an application to some countries. The commands start with `rakitra-waf access`. The same topic for the [TUI](../tui/ips-and-countries.md) and the [web panel](../web/ips-and-countries.md).

## Block someone who attacks you

1. See what the visitor did:

   ```sh
   rakitra-waf events list --client 203.0.113.9
   ```

2. Deny the address for a week. Choose an end date, because other people may get the same address later:

   ```sh
   rakitra-waf access add 203.0.113.9 --reason "Scanning the shop" --expires 7d
   ```

3. Check it later. `hits` counts how often it refused someone:

   ```sh
   rakitra-waf access list
   ```

## How the lists work

| List | What it does |
|---|---|
| `deny` | Refuses the visitor |
| `allow` | Lets the visitor in, also when a deny list has the same address. Rules still inspect the requests |
| `only` | For countries. Visitors from all other countries are refused |

An entry is for all applications, unless you add `--app`. An entry only refuses visitors in applications in block mode.

## access list

Shows all entries, the newest first.

```
rakitra-waf access list [OPTIONS]
```

It has no options of its own.

```console
$ rakitra-waf access list
    5  ⊘ deny   203.0.113.51          all applications  permanent  hits 0  Imported (alex (uid 1000))
    4  ⊘ deny   203.0.113.50          all applications  permanent  hits 0  Reported by hosting (alex (uid 1000))
    3  ✓ allow  192.0.2.10            shop  permanent  hits 0  Office (alex (uid 1000))
    2  ⊘ deny   198.51.100.0/24       all applications  until 2027-01-06 00:40 +07:00  hits 0  Scanning (alex (uid 1000))
    1  ⊘ deny   203.0.113.9           all applications  until 2027-01-06 00:40 +07:00  hits 0  Scanning (alex (uid 1000))
```

The columns are the number of the entry, the list, the value, the application, how long it lasts, how often it was used, the reason, and who added it. Entries from the configuration file have no number. You change those [in the file](../../configuration/apps.md#access).

## access add

Adds one or more entries. It shows them, and how recorded requests of the last 7 days would have been treated.

```
rakitra-waf access add [OPTIONS] [VALUES]...
```

| Argument or option | Default | Meaning |
|---|---|---|
| `[VALUES]...` | optional | IP addresses, networks such as `203.0.113.0/24`, two-letter country codes, or network numbers (ASN), depending on `--kind`. May be left out with `--file` |
| `--file <FILE>` | not set | CSV: one value per line, an optional reason in the second column. |
| `--kind <KIND>` | `ip` | What the values are. One of `ip`, `country`, `asn` |
| `--list <LIST>` | `deny` | What happens to these visitors. One of `deny` (deny), `allow` (allow, even if it is on the deny list. Rules still apply), `only` (allow only this country) |
| `--app <APP>` | not set | Only this application. |
| `--reason <REASON>` | empty | Why you add it. Shown in the list later. |
| `--expires <EXPIRES>` | not set | How long it lasts, e.g. 12h or 7d. Permanent if empty. |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf access add 203.0.113.9 198.51.100.0/24 --reason Scanning --expires 7d --dry-run
    -  ⊘ deny   203.0.113.9           all applications  until 2027-01-06 00:40 +07:00  hits 0  Scanning (alex (uid 1000))
    -  ⊘ deny   198.51.100.0/24       all applications  until 2027-01-06 00:40 +07:00  hits 0  Scanning (alex (uid 1000))

Effect on the last 7 days of recordings
  Checked        12 of 12 recordings
  Now blocked    0
  Now allowed    0
  Now flagged    0
  No longer hit  0
  Unchanged      12
Warning: blog, shop is not in Protect mode, so nothing is refused there
```

```console
$ rakitra-waf access add 203.0.113.9 198.51.100.0/24 --reason Scanning --expires 7d --yes
Warning: blog, shop is not in Protect mode, so nothing is refused there
Entries added: 2.
```

`198.51.100.0/24` is a network, all addresses from `198.51.100.0` to `198.51.100.255`. The warning says that these applications only record, so the entry refuses nobody yet.

Allow your office in one application:

```console
$ rakitra-waf access add 192.0.2.10 --list allow --app shop --reason Office --yes
Entries added: 1.
```

Deny a country, or allow only one country:

```sh
rakitra-waf access add XX --kind country --reason "No customers there"
rakitra-waf access add ID --kind country --list only --app shop --reason "Only sells in Indonesia"
```

Deny a whole network by its number:

```sh
rakitra-waf access add 64500 --kind asn --reason "Hosting company that only sends scans"
```

Countries and networks need a [database](#access-geoip). Without it:

```console
$ rakitra-waf access add XX --kind country --reason "No customers there" --yes
Failed: there is no GeoIP database for countries yet. Install one first
```

Many addresses at once go in a CSV file. Each line has a value, and after a comma the reason if you want one:

```
203.0.113.50,Reported by hosting
203.0.113.51
```

```console
$ rakitra-waf access add --file list.csv --reason Imported --yes
Warning: blog, shop is not in Protect mode, so nothing is refused there
Entries added: 2.
```

`--reason` fills in the lines without their own reason.

A value that is not an address is refused, and nothing is added:

```console
$ rakitra-waf access add 300.1.1.1 --yes
Failed: "300.1.1.1" is not an IP or CIDR
```

## access remove

Deletes entries by their number.

```
rakitra-waf access remove [OPTIONS] <IDS>...
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<IDS>...` | required | Numbers of the entries, from `access list` |
| `--dry-run` | off | Only show the effect. Nothing changes. |
| `--yes` | off | Do not ask for confirmation. |

```console
$ rakitra-waf access remove 2 --yes
Entries deleted: 1.
```

Several at once:

```sh
rakitra-waf access remove 4 5
```

```console
$ rakitra-waf access remove 999 --yes
Failed: the entry does not exist, has expired, or is written in the configuration file
```

## access geoip

Installs the database that says which country or network an address belongs to. Rakitra WAF does not include one. You can get one from MaxMind, DB-IP, or IPinfo. Choose the MMDB format.

```
rakitra-waf access geoip [OPTIONS] <KIND> <FILE>
```

| Argument or option | Default | Meaning |
|---|---|---|
| `<KIND>` | required | What the database is about. One of `country`, `asn` |
| `<FILE>` | required | The `.mmdb` file on this computer. |

```console
$ rakitra-waf access geoip country country.mmdb
Country database is now in use.
```

The other kind is `asn`:

```sh
rakitra-waf access geoip asn asn.mmdb
```

Addresses move between countries, so repeat this every few months with a new file. After this, events also show the country of each visitor.

---

Previous: [Rules in the CLI](rules.md) · Next: [Bots, limits, and gate in the CLI](bots-limits-and-gate.md)
