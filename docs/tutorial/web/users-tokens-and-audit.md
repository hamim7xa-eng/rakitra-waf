# Users, tokens, and audit in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

People sign in with an account. Programs use a token. The audit log shows who did what. All three are under Settings, and only admins see them. The same topic for the [CLI](../cli/users-tokens-and-audit.md) and the [TUI](../tui/users-tokens-and-audit.md).

## Users

Choose Settings, Users. Each person has a line with the name, email address, role, and applications, when they last signed in, and their state:

| State | Meaning |
|---|---|
| Can sign in | Everything works |
| Has to choose a new password | Invited, or the sign-in was reset |
| Turned off | Cannot sign in |

`You` marks your own account. Another admin can change it. You cannot do that yourself, so that nobody locks themselves out.

### Invite someone

Mira helps with the shop. She may decide about blocked visitors, but not change rules.

1. Choose `Invite someone`.
2. Type `Their email`: `mira@example.com`. She signs in with it. No email is sent.
3. Under `What may this person do?`, choose Operator.
4. Under `For which applications?`, choose `Only some`, and then `shop`.
5. Choose `Make the invitation`.
6. Copy the code. It is shown only once, works once, and ends after 24 hours. Send it in a way that others cannot read.
7. Also send the address that the window shows. Mira opens it, enters the code, and chooses her own password.

If the window says `This address only works on this server`, others cannot open the panel yet. First set up [remote access](../../configuration/server.md#remote-access), or let them use an SSH tunnel.

| Role | What it may do |
|---|---|
| Viewer | Looks at applications, events, and statistics. Cannot change anything |
| Operator | Handles daily work: decides about blocked visitors, makes exceptions, blocks IPs, and turns protection on or off |
| Admin | Can do everything, also change rules and settings, and manage people. Always has all applications |

With `All of them`, the person also sees applications that you add later. With `Only some`, they do not see the others, or anything about the whole server.

### Change access

Choose `Change access` on a person, choose another role or other applications, and confirm. It works right away.

### Someone lost a password or phone

Choose `Reset`. They are signed out everywhere, and the old password and authenticator app stop working. You get a code for them to start again, as with an invitation. Make sure that you really talk to your colleague, for example by calling them.

### Someone leaves

Choose `Turn off`. They are signed out everywhere and cannot sign in until you choose `Turn on`. Then the old password and authenticator app work again. Also withdraw the tokens that this person knows.

## API tokens

A token is a password for a program, for example a script that blocks an IP or a report that reads events. Choose Settings, API tokens.

`Tokens in use` shows for each token what it may use, for which applications, who made it, when it stops working, and when it was last used. `Tokens that no longer work` has the old ones. `How a program uses it` has an example that lists your applications.

### Create a token

Example: a weekly report reads the events of the shop.

1. Choose `Create token`.
2. `Which program is it for?` Type `Weekly report`. The name shows up in the audit log.
3. `For which applications?` Choose `Only some`, and then `shop`.
4. `What may it do?` For each subject, choose No, View, or Change. Choose View for Events, and leave the rest at No.
5. `How long should it work?` Choose 3 months.
6. Choose `Create token`.
7. Copy it. It is shown only once. Put it in the settings of the program now.

| Subject | What it is about |
|---|---|
| Applications | Changing means turning protection on or off |
| Rules | What is looked for in requests |
| IPs and countries | Who may open the applications |
| Events | Changing means deciding if it was a real visitor |
| Exceptions | What is let through on purpose |
| Try a change | Test a rule on requests from the past |
| AI Advisor | Ask about an event. It only gets to see what the token may view |
| AI chat | Ask in your own words. It only reads what the token may view |
| Configuration | All settings, also those of applications and rules. With Change, the program can change every setting, and also turn the protection off |
| Security check | Look for ways around the protection |
| Audit log | Who did what in the panel |
| Backups | Make, download, and restore them |
| Updates | Look for new versions and prepare them |

The last five are for the whole server, so they are left out when you choose `Only some`.

`Withdraw` ends a token right away. This cannot be undone, but you can create a new one. To replace a token without a break, create the new one first, change the program, and then withdraw the old one.

The [HTTP API](../../api/README.md) explains how to use a token.

## Audit log

Choose Settings, Audit log. You see who did what, and when, sorted by day. Nobody can change it, not even an admin.

| Filter | Meaning |
|---|---|
| What | Everything, or one subject, such as Signing in, People, Rules, or Backups |
| Who | An email address, or the name of a token |
| When | 24 hours, 7 days, 30 days, or All |

Each line also says where it was done: in the panel, on the command line, in the terminal screens, or by a program, and from which address. `By itself` means that the server did it. These labels mean that something did not happen:

| Label | Meaning |
|---|---|
| Refused | The change was not valid |
| Did not work | Something went wrong |
| `⊘ Not allowed` | This person or program may not do it |

`Export JSON` downloads everything that fits the filters. `Show more` loads older lines.

Example: who changed the settings this week? Choose Configuration under What, and `7 days` under When.

---

Previous: [AI Advisor and AI chat in the web panel](ai-advisor-and-chat.md) · Next: [Notifications, metrics, and syslog in the web panel](notifications-metrics-and-syslog.md)
