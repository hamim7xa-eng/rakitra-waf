# Bots, limits, and gate in the CLI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [CLI tutorial](README.md)

These protections have no command of their own. They are settings of an application, and you change them with [`app set`](applications.md#app-set). The same topic for the [TUI](../tui/bots-limits-and-gate.md) and the [web panel](../web/bots-limits-and-gate.md).

Each part links to the page with all its settings. The examples can be copied. Keep the single quotes around the lists and objects.

> [!TIP]
> Add `--dry-run` first. Most of these have their own `mode`. Start with `detect`, look at the [events](events.md), and change it to `block` when only bad visitors are found.

## Limit how much one visitor can ask

At most 60 searches per minute from one address:

```sh
rakitra-waf app set shop rate_limits='[{"name":"search","path":"/search","requests":60,"seconds":60,"mode":"detect"}]'
```

A visitor over the limit gets status `429`. The event names the limit as `rate:search`. All settings: [Rate limits](../../configuration/apps.md#rate-limits).

## Protect a login

Lock out an address after 3 wrong passwords:

```console
$ rakitra-waf app set shop login_protection='[{"name":"login","path":"/login","attempts":3,"mode":"block"}]' --yes --accept-loosening
Applied as version 29.
```

Rakitra WAF recognizes a wrong password by the answer of your application, status `401` or `403` by default. If yours answers something else, set `failure_status`. All settings: [Login protection](../../configuration/apps.md#login-protection).

See who is locked out, and let someone back in:

```console
$ rakitra-waf app locks shop
Nothing is locked out.
```

```console
$ rakitra-waf app unlock shop 6408500842433604016
The lock was released.
```

## Check for a real browser

A challenge is a small calculation that a browser does by itself. Simple bots fail it, and so do scripts and mobile apps, so choose the path with care. With `when` set to `suspicious`, only visitors that already look suspicious are asked.

```sh
rakitra-waf app set shop challenge='{"path":"/register","when":"always","mode":"detect"}'
```

To use the CAPTCHA of a provider instead, set its name and site key, and give the secret key as a file:

```sh
rakitra-waf app set shop challenge='{"path":"/register","mode":"block","captcha":{"provider":"turnstile","site_key":"0x4AAA"}}' \
  --captcha-secret-file captcha-secret.txt
```

All settings: [Challenge](../../configuration/apps.md#challenge).

## Find visitors that behave like a scanner

`behavior` watches what one address does over time, such as opening many pages that do not exist:

```sh
rakitra-waf app set shop behavior='{"mode":"detect"}'
```

All settings: [Behavior](../../configuration/apps.md#behavior).

## Hold visitors in a waiting room

At a sale, let 500 people in at a time. The others see a page that lets them in when there is room:

```sh
rakitra-waf app set shop waiting_room='{"max_visitors":500}'
```

All settings: [Waiting room](../../configuration/apps.md#waiting-room). Turn it off with `waiting_room=null`.

## Stop a form from being sent twice

```sh
rakitra-waf app set shop anti_replay='{"path":"/checkout","mode":"detect"}'
```

All settings: [Anti-replay](../../configuration/apps.md#anti-replay).

## Put a password in front

A gate asks for a password before anybody sees a page. It fits an admin area or a test site.

1. Write the password in a file that only you can read:

   ```sh
   install -m 600 /dev/null gate.txt && nano gate.txt
   ```

2. Turn on the gate:

   ```sh
   rakitra-waf app set shop gate.kind=password gate.path='/admin/*' --gate-password-file gate.txt
   ```

3. Delete the file. The server has its own copy.

To let people sign in with your identity provider, use the kind `oidc` and give the client secret as a file:

```sh
rakitra-waf app set shop gate='{"kind":"oidc","path":"/admin/*","issuer":"https://id.example.com","client_id":"shop","emails":["alex@example.com"]}' \
  --gate-secret-file oidc-secret.txt
```

An LDAP directory works the same way, with the kind `ldap`.

The gate also works while the application is in detect mode or off. All settings: [Gate](../../configuration/apps.md#gate).

## Make pages harder to read for bots

```sh
rakitra-waf app set shop dynamic='{"path":"/pricing"}'
```

The page gets a different form at each visit. It looks the same to people. Search engines may read it less well.

All settings: [Dynamic](../../configuration/apps.md#dynamic).

## Limit the size of a request

Every application has limits for the length of an address, the number of headers and parameters, and the size of a body. For an application that accepts files up to 50 MB:

```sh
rakitra-waf app set shop limits.body_bytes=52428800
```

This weakens protection a little, so the command asks for your agreement. All settings: [Limits](../../configuration/apps.md#limits).

## Turn one off

Set it to `null`, or to an empty list:

```sh
rakitra-waf app set shop challenge=null
rakitra-waf app set shop rate_limits='[]'
```

---

Previous: [IPs and countries in the CLI](ips-and-countries.md) · Next: [API protection in the CLI](api-protection.md)
