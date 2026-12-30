# IPs and countries in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

Who may open your applications, whatever they send. Choose Protection, IPs and countries. This needs the role Operator. The same topic for the [CLI](../cli/ips-and-countries.md) and the [TUI](../tui/ips-and-countries.md).

## The page

There are three lists. Choose one at the top:

| List | What it is for |
|---|---|
| IP addresses | Block an attacker, or always let in your office or a payment service |
| Countries | Block some countries, or let in only the ones you serve |
| Networks (ASN) | Block everything from one hosting or internet provider, by its ASN number |

Each line shows the value, the reason, who added it, for which application, and when it ends. `Blocked nothing yet` means that it was not needed so far. Lines with `Written in the configuration file` can only be changed there.

`Search the list` looks for a value, reason, or person.

## Block an IP address

1. Choose `IP addresses`, and then `Add IPs`.
2. Choose `Block`.
3. Type `203.0.113.9` under `IP addresses or ranges`. Put each one on its own line. `203.0.113.0/24` is a range of 256 addresses.
4. Under For, choose one application, or leave `All applications`.
5. Type a Reason, such as `Scanning the shop`, so that others know later why it is there.
6. Choose `Ends after`: 1 hour, 1 day, 7 days, 30 days, or Never. Other people may get the same address later, so an end is better.
7. Choose `See the effect`. The panel says what would have happened to requests of the last 7 days.
8. Choose `Use it now`. It works right away.

A blocked visitor is only refused in applications that are in Protect mode.

On an [event](events.md#what-you-can-do), `Block IP` and `Block country` open the same window with the visitor filled in.

## Always let in an address

Do the same with `Always let in`. The visitor gets in even when another list blocks them. The rules still check what they send. Use it for your office, or for a payment service that calls your website.

## Block countries, or let in only some

These need a [location database](#install-a-location-database).

1. Choose `Countries`, and then `Add countries`.
2. Choose what should happen:

   | Choice | Meaning |
   |---|---|
   | Block these countries | Everyone else gets in, also when their country is unknown |
   | Let in only these countries | Everyone else is blocked, also when their country is unknown |

3. Find a country with `Search countries` and select it. Repeat this for the others.
4. Fill in For, Reason, and `Ends after`, and choose `See the effect`. Check that your real visitors still get in.
5. Choose `Use it now`.

People who travel or use a VPN seem to be somewhere else. Do not use this as your only protection.

## Block a network

Choose `Networks (ASN)`, and then `Add networks`. Type the number, such as `64500`. The detail of an event shows the number of a visitor. A network can be very large: blocking one of an internet provider refuses all its customers.

## Add many at once

`Import CSV` reads a file. The first column is an IP address or range, and the second column is a reason, which is optional:

```text
203.0.113.50,Reported by hosting
203.0.113.51
```

Choose `What should happen?`, the CSV file, and the other fields. The Reason that you type here is used for rows without their own.

## Remove from a list

Choose `Remove` on a line. For more at once, tick them and choose `Remove selected`. The panel shows the effect before you confirm.

## Install a location database

`Location databases` at the bottom of the page has a line for Country and one for Network (ASN). They tell which country and network an IP belongs to. Rakitra WAF cannot include them because of their licenses.

1. Download an `.mmdb` file, for example from MaxMind or DB-IP.
2. Choose `Upload`, or `Replace` if there is one already, and select the file.
3. The line shows `✓ Installed` with the name and date.

After three months the page warns that some IPs may have moved. Replace the file then. Only an admin can install a database.

---

Previous: [Rules in the web panel](rules.md) · Next: [Bots, limits, and gate in the web panel](bots-limits-and-gate.md)
