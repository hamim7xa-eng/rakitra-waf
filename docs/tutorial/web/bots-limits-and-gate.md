# Bots, limits, and gate in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

These settings protect against visitors who ask too much, guess passwords, or are not people at all. Open an application and choose a section. The same topic for the [CLI](../cli/bots-limits-and-gate.md) and the [TUI](../tui/bots-limits-and-gate.md).

Only an admin can change them. Your changes are kept until you choose `Review changes`, as explained in [How to change a setting](applications.md#how-to-change-a-setting).

Many settings have their own Mode:

| Mode | Meaning |
|---|---|
| Protect | Acts on the visitor. Only while the application itself is in Protect mode |
| Detect | Only records what it would have done. A good way to start |
| Off | Does nothing, but keeps these settings |

## Limit how much one visitor can ask

Section `Limits and logins`, part `Rate limits`. This stops scrapers and floods that would slow your application down. Example: nobody needs to search more than 30 times per minute.

1. Choose `+ Limit`.
2. Name: `search`. Page: `/search*`. Maximum requests: `30`. Within: `1 minutes`.
3. Leave Mode at Detect, and choose `Keep`.
4. Choose `Review changes`, and then `Apply`.
5. Look at the [events](events.md) for some days. If only programs were found, `Edit` the limit and choose Protect.

| Field | Meaning |
|---|---|
| Name | Lowercase letters, numbers, and hyphens |
| Maximum requests, Within | How many requests in how much time |
| Page | `/*` means every page. `/api/*` means everything below `/api` |
| Request methods | None chosen applies to every method |
| Count per | `ip` counts each visitor address. `header:x-api-key` counts each value of that header. Visitors choose those values themselves, so also add a limit per `ip` |
| Mode | See above |
| Over the limit | `Refuse`: the visitor gets HTTP 429 until the period is over. `Check the browser`: a real browser solves a short calculation and continues. Programs without JavaScript do not |

Offices and phone companies put many people behind one address, so do not set the number too low. If you have no idea, start with 300 requests per minute in Detect mode.

## Protect a login

Part `Login protection` locks someone out for a while after too many wrong passwords. Choose `+ Login page`.

| Field | Meaning |
|---|---|
| Name | Lowercase letters, numbers, and hyphens |
| Address the login form is sent to | WordPress uses `/wp-login.php`, many others `/login` |
| Request methods | Usually POST |
| Status of a failed login | What your application answers to a wrong password, usually 401 or 403. If it answers 200, failures cannot be recognized. Use a rate limit instead |
| Field with the user name | For example `email`. Then failures count per address and account. Empty counts per address only |
| Allowed failures, Within | How many failures in how much time |
| Lock out for | How long the visitor has to wait |
| Mode | See above |

## Unlock a visitor

Part `Locked out now` lists visitors who failed to log in too often. The lock ends by itself. To let someone in earlier, for example a colleague, choose `Unlock`. `Reload` reads the list again.

## Check for a real browser

Section Bots, part `Browser check`. The browser of the visitor solves a short calculation before it may continue. People hardly notice it. Programs without JavaScript do not get through.

| Setting | Meaning |
|---|---|
| Who is checked | `Suspicious visitors`: only visitors that a rule, a limit, or their behavior made suspicious. `Everyone`: every visitor, once per period. That also stops search engines and apps |
| Difficulty | `Light`, `Medium`, or `Heavy`. Harder costs bots more, but old phones take longer too |
| Page | `/*` means every page |
| Do not ask again for | How long a visitor who passed is left alone |
| Use a CAPTCHA instead | A puzzle from another company, with an account of your own. If it cannot be reached, the calculation takes its place |
| Provider | Turnstile, hCaptcha, or reCAPTCHA. Create a site there first. It gives you two keys |
| Site key | Visitors can see this one |
| Secret key | Stored on the server and never shown again |

Example: programs fill in your contact form. Turn on `Browser check`, set Mode to Detect, `Who is checked` to Everyone, and Page to `/contact`. Apply it, look at the events, and then choose Protect.

## Find visitors that behave like a scanner

Part `Suspicious behavior` recognizes visitors who cause many errors, such as scanners that try hundreds of addresses that do not exist.

| Setting | Meaning |
|---|---|
| Pages that do not exist (404) | How many one address may ask for. 0 does not count them |
| Other errors | How many one address may cause. 0 does not count them |
| Within | The time in which they are counted |
| Stop the visitor for | How long it lasts |
| What happens then | `Refuse`: all requests from that address are refused. `Check the browser`: the visitor has to pass the browser check |

If your own website has many missing images or broken links, repair those first. Otherwise normal visitors reach the number too.

## Hold visitors in a waiting room

Part `Waiting room` lets in a limited number of visitors at once and shows the others a queue. Use it for sales and other busy moments. It only works in Protect mode.

| Setting | Meaning |
|---|---|
| Visitors at the same time | How many may be inside |
| Give up a place after | Without any request from that visitor |

Example: your server can handle about 500 visitors. Turn it on before the sale with `500` and `5 minutes`, and turn it off afterwards.

## Stop a form from being sent twice

Part `One-time requests`. A request works only once, so someone who copies it cannot send it again. Use it for payments and similar forms. Start in Detect mode, because pages that send many requests at once may be refused.

| Setting | Meaning |
|---|---|
| Page | For example `/pay` |
| Request methods | Usually POST |
| Valid for | How long a page may be open before its form is sent |

## Make pages harder to copy

Part `Changing pages` serves pages in a different form on every visit. Search engines cannot read them either, so do not use it for pages that people should find.

| Setting | Meaning |
|---|---|
| Page | Which pages |
| Change the HTML | On or off |
| Change the JavaScript | Only for classic scripts. Module scripts stop working |

Test your website after you turn this on.

## Put a sign-in page in front

Section `Sign-in gate`. Nobody reaches your application without signing in, not even to see its login page. This fits test sites, admin panels, and internal tools. The gate stays on even when protection is turned off.

`How people sign in` has three choices:

| Choice | When |
|---|---|
| Shared password | One password for everyone. The quickest way to hide a test site |
| Company account (OIDC) | People use an account they already have, for example at Google, Microsoft, or Keycloak |
| Company directory (LDAP) | People use their name and password from your own directory server |

Example with a shared password:

1. Turn on `Sign-in gate` and choose `Shared password`.
2. Type a Password of at least 8 characters.
3. Type `/admin/*` in Page to protect only that part. `/*` protects everything.
4. Choose `Stay signed in for`, such as `12 hours`.
5. Choose `Review changes`, and then `Apply`.

If you replace the password later, everyone has to sign in again.

For a company account:

1. The page shows a redirect address. Register Rakitra WAF at your provider with that address. The provider gives you a client ID and a client secret.
2. Fill in `Address of the provider (issuer)`, such as `https://accounts.google.com`, `Client ID`, and `Client secret`.
3. Say who may enter, with `Who may enter: email addresses` and `Who may enter: everyone with an address at`. If both are empty, every account at the provider gets in. With a public provider such as Google, that is anyone.

For a company directory, fill in `Address of the directory server`, such as `ldaps://ldap.example.com`, and `Name to sign in with (bind DN)`. `{username}` is replaced by what the person types, for example `uid={username},ou=people,dc=example,dc=com`.

---

Previous: [IPs and countries in the web panel](ips-and-countries.md) · Next: [API protection in the web panel](api-protection.md)
