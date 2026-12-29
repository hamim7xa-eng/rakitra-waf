# Bots, limits, and gate in the TUI

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [TUI tutorial](README.md)

These settings protect against visitors who ask too much, guess passwords, or are not people at all. Press `2`, open an application, and press Tab until you are at the right tab. The same topic for the [CLI](../cli/bots-limits-and-gate.md) and the [web panel](../web/bots-limits-and-gate.md).

You change a draft. Press `s` to review and save it, as explained in [How to change a setting](applications.md#how-to-change-a-setting).

Most of these settings have a mode of their own. Detect records what would happen. Protect acts on the visitor, but only while the application itself is in Protect mode. Start with Detect, look at the [events](events.md) for a few days, and then switch.

## Limit how much one visitor can ask

Open the tab `Limits and logins`.

```text
─ Applications › shop ──────────────────────────────────────────────────────────────────────────────────
  Overview   Connection   HTTPS   Detection  [Limits and logins]  Bots   API protection  ›

 > Locked out now                 Press Enter to see them and unlock
   Login protection               /login: 3 failures within 10 minutes, then locked for 15 minutes, ● P

 Visitors who failed to sign in too often. The lock ends by itself. Press n for a rate limit, or g to
 protect a login.

 [←→] change  [Enter] edit  [n] rate limit  [g] login protection  [d] remove  [s] save  [?] help
```

Example: nobody needs to search more than 30 times per minute.

1. Press `n`.

   ```text
   ┌ Rate limit ──────────────────────────────────────────────────────────────┐
   │ > Name                                                                   │
   │   Page              /*                                                   │
   │   Method                                                                 │
   │   Maximum requests  300                                                  │
   │   Within            1 minute                                             │
   │   Count per         ip                                                   │
   │   Mode              < Detect >                                           │
   │   Over the limit    < Refuse >                                           │
   │                                                                          │
   │ Lowercase letters, numbers, and hyphens.                                 │
   │                                                                          │
   │                                                                          │
   └──────────────────────────────────────────────────────────────────────────┘
   [↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
   ```

2. Type `search` as Name and `/search*` as Page.
3. Change Maximum requests to `30`, and leave Within at `1 minute`.
4. Press Enter, then `s`, then Enter.
5. After a few days without surprises in the events, select the line, press Enter, set Mode to Protect, and save again.

| Field | Meaning |
|---|---|
| Name | Lowercase letters, numbers, and hyphens. You see it on events |
| Page | `/*` means every page. `/api/*` means everything below `/api` |
| Method | Such as `POST`. Empty means all |
| Maximum requests | Of one visitor, within the time below |
| Within | Such as `60 seconds` or `10 minutes` |
| Count per | `ip` counts each address. `header:x-api-key` counts each value of that header. Visitors choose a header themselves, so also add a limit per `ip` |
| Mode | Detect, Protect, or Off |
| Over the limit | Refuse, or Check the browser |

Offices and phone companies put many people behind one address. Do not set the maximum too low.

## Protect a login

This locks an address out after too many wrong passwords. On the tab `Limits and logins`, press `g`.

```text
┌ Login protection ────────────────────────────────────────────────────────┐
│ > Name                 login                                             │
│   Address of the form  /login                                            │
│   Method               POST                                              │
│   Status of a failure  401, 403                                          │
│   Field with the name                                                    │
│   Allowed failures     5                                                 │
│   Within               10 minutes                                        │
│   Lock out for         15 minutes                                        │
│   Mode                 < Detect >                                        │
│                                                                          │
│ Lowercase letters, numbers, and hyphens.                                 │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
[↑↓] move between fields  [←→] change choice  [Enter] next  [Esc] cancel
```

| Field | Meaning |
|---|---|
| Name | Lowercase letters, numbers, and hyphens |
| Address of the form | Where the login form is sent to. WordPress uses `/wp-login.php`, many others `/login` |
| Method | Usually `POST` |
| Status of a failure | What your application answers to a wrong password, usually 401 or 403 |
| Field with the name | The field with the account, such as `email`. Then failures count per address and account. Empty means per address only |
| Allowed failures | How many wrong passwords are allowed |
| Within | The time in which they are counted |
| Lock out for | How long the visitor has to wait |
| Mode | Detect, Protect, or Off |

Some applications answer 200 to a wrong password. Rakitra WAF cannot see the difference then. Use a rate limit on the address of the form instead.

## Unlock a visitor

A colleague typed a wrong password too often and cannot wait.

1. On the tab `Limits and logins`, select `Locked out now` and press Enter.
2. You see each locked visitor with the columns RULE, ADDRESS, ACCOUNT, and TIME LEFT. ACCOUNT shows only the first letter of the account name, or `-` when only the address is counted.
3. Select the right line, press `b`, and press Enter. This address can try again right away.

When nobody is locked out, the list says so:

```text
─ Applications › shop › Locked out of shop ─────────────────────────────────────────────────────────────
 Nobody is locked out.

 [b] unlock  [Esc] close  [?] help
```

## Check for a real browser

Open the tab Bots.

```text
─ Applications › shop ──────────────────────────────────────────────────────────────────────────────────
  Overview   Connection   HTTPS   Detection   Limits and logins  [Bots]  API protection  ›

 > Browser check                  < Off >
   Suspicious behavior            < Off >
   Waiting room                   < Off >
   One-time requests              < Off >
   Changing pages                 < Off >

 The visitor's browser solves a short calculation before it may continue. People hardly notice it.
 Programs without JavaScript do not get through.

 [←→] change  [Enter] edit  [v] who would be blocked  [s] save  [e] edit as text  [?] help
```

`Browser check` lets the browser of a visitor solve a short calculation. People hardly notice it. Programs without JavaScript do not get through. Set it to On, and these settings appear:

| Setting | Meaning |
|---|---|
| Mode | Detect, Protect, or Off |
| Who is checked | Only suspicious visitors, or Everyone |
| Difficulty | Low, Medium, or High. Higher takes longer, also on an old phone |
| Page | Where the check works. `/*` means everywhere |
| Do not ask again for | How long a visitor who passed is left alone |
| Use a CAPTCHA instead | A puzzle of another company, with an account of your own. If that company cannot be reached, the calculation takes its place |
| Company | Turnstile, hCaptcha, or reCAPTCHA |
| Site key | From your account there. Visitors can see it |
| Secret key | From your account there. Enter opens a field for a new one. It is never shown again |

Programs that you want to let in, such as an app or a payment company that calls your website, cannot solve the calculation. Limit Page to the part that people use.

## Find visitors that behave like a scanner

`Suspicious behavior` on the tab Bots recognizes visitors who cause many errors, such as scanners that try hundreds of addresses that do not exist.

| Setting | Meaning |
|---|---|
| Mode | Detect, Protect, or Off |
| Missing pages (404) | How many one address may ask for. `0` does not count them |
| Other errors | How many one address may cause. `0` does not count them |
| Within | The time in which they are counted |
| Stop the visitor for | How long the visitor is stopped |
| What happens | Refuse, or Check the browser |

If your own website has many broken links or missing images, repair those first. Otherwise normal visitors reach the number too.

## Hold visitors in a waiting room

`Waiting room` lets in a limited number of visitors at once and shows the others a queue. Use it for a sale or another busy moment. It only works while the application is in Protect mode.

| Setting | Meaning |
|---|---|
| Visitors at once | How many may be inside |
| Give up a place after | Without any request from that visitor |

Example: your server can handle about 500 visitors. Set Waiting room to On, Visitors at once to `500`, and Give up a place after to `5 minutes`. Press `s` before the sale starts, and turn it off afterwards.

## Stop a form from being sent twice

`One-time requests` lets a request work only once, so someone who copies it cannot send it again. Use it for payments and similar forms.

| Setting | Meaning |
|---|---|
| Mode | Detect, Protect, or Off. Start in Detect mode |
| Page | Such as `/pay` |
| Methods | Such as `POST` |
| Valid for | How long a page may be open before its form is sent |

## Make pages harder to copy

`Changing pages` serves pages in a different form on every visit. That makes copying them harder. Search engines cannot read them either, so do not use it for pages that people must find with Google.

| Setting | Meaning |
|---|---|
| Page | Which pages |
| Change the HTML | Yes or No |
| Change the JavaScript | Yes or No. Only for classic scripts. Module scripts stop working |

Test your website after you turn this on.

## Put a sign-in page in front

Nobody reaches the application without signing in first. This fits test sites, admin panels, and internal tools. Open the tab `Sign-in gate`.

```text
─ Applications › shop ──────────────────────────────────────────────────────────────────────────────────
 ‹  HTTPS   Detection   Limits and logins   Bots   API protection  [Sign-in gate]  Block page

 > Sign-in gate                   < Off >
   Visitors not on a list         < May enter >
   Always let in these IPs        -
   Block these IPs                -
   Block these countries          -
   Only these countries           -
   Block these networks (ASN)     -

 Puts a sign-in page in front of your application. Nobody reaches it without signing in. For test
 sites, admin panels, and internal tools.

 [←→] change  [Enter] edit  [v] who would be blocked  [s] save  [e] edit as text  [?] help
```

Example: a password for everything below `/admin`.

1. Set `Sign-in gate` to On.
2. Leave `How to sign in` at `Shared password`.
3. Select Password, press Enter, type a long password, and press Enter.
4. Select Page, press Enter, type `/admin/*`, and press Enter.
5. Press `s`, and then Enter.

The gate works in every mode of the application, also in Detect.

### Settings on the tab Sign-in gate

| Setting | Meaning |
|---|---|
| How to sign in | Shared password, Company account (OIDC), or Company directory (LDAP) |
| Password | For a shared password. Never shown again |
| Provider (issuer) | For OIDC. The address of the provider, such as `https://accounts.google.com` |
| Client ID | For OIDC. From the provider |
| Client secret | For OIDC. From the provider. Never shown again |
| Who may enter: emails | For OIDC. Single email addresses |
| Who may enter: domains | For OIDC. Everyone with an email address at this domain |
| Directory server | For LDAP. The address, such as `ldaps://ldap.example.com` |
| Name to sign in with | For LDAP. The bind DN of the directory |
| Page | `/*` protects everything. `/admin/*` only that part |
| Stay signed in for | After this time people sign in again |
| Visitors not on a list | May enter, or Are refused |
| Always let in these IPs | Addresses and ranges |
| Block these IPs | Addresses and ranges |
| Block these countries | Two letters each, such as `ID` |
| Only these countries | Visitors from all other countries are refused |
| Block these networks (ASN) | Such as `AS64500` |

If you leave both lists `Who may enter` empty, every account at the provider gets in. With a public provider such as Google, that is anyone.

The last six settings work without the gate too. They are part of the settings of this application. The screen [IPs and countries](ips-and-countries.md) does the same with a reason and an end. Countries and networks need a [location database](ips-and-countries.md#install-a-location-database).

[Gate](../../configuration/apps.md#gate) explains what to fill in at the provider.

---

Previous: [IPs and countries in the TUI](ips-and-countries.md) · Next: [API protection in the TUI](api-protection.md)
