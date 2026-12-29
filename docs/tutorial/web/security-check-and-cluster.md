# Security check and cluster in the web panel

[Rakitra WAF documentation](../../README.md) › [Tutorials](../README.md) › [Web panel tutorial](README.md)

The security check looks for ways around the protection. The page Servers shows how several servers work together. Both are under Server and need the role Operator. The same topic for the [CLI](../cli/security-check-and-cluster.md) and the [TUI](../tui/security-check-and-cluster.md).

## Security check

Choose Server, Security check. The check starts by itself. It looks at your settings and tries a few connections, and it changes nothing. `Check again` repeats it.

Problems are sorted by how urgent they are:

| Label | Meaning |
|---|---|
| Fix now | Attackers may get around the protection |
| Better to fix | Nothing is wide open, but the protection can be better |
| Good to know | For your information |

Each one says why it matters, what to do, and for which application. The button, such as `Open HTTPS`, goes to the right setting. `Already fine` lists what is good.

These are the problems that you can see:

| Problem | What to do |
|---|---|
| Attackers may reach your application directly | Let the firewall of the application accept only the IP of this server, or use a private network. Then try to open the address from another computer. It should not answer |
| Your application also answers without protection | Let the application listen on `127.0.0.1` only, or close its port in the firewall |
| The domain skips the protection | Change the DNS of the domain, so that it points to this server |
| Visitors can pretend to have another IP | Under `Trusted proxies`, keep only the addresses of the CDN or proxy that is really in front of this server |
| All visitors seem to have the same IP | Add the addresses of your CDN or proxy under `Trusted proxies` |
| The connection is not encrypted | Turn on HTTPS |
| Visitors can stay on the unencrypted address | Turn on `Send visitors to HTTPS` |
| Browsers do not remember to use HTTPS | Turn on `Make browsers remember HTTPS` once HTTPS has worked well for a while |
| The certificate needs attention | Look at what went wrong, or install another certificate |
| Nobody checks if this is your real application | Tell which authority signed the certificate of the application, and turn on `Verify its certificate` |
| This application is not protected | Turn protection on. Start with only recording if you are not sure |
| Attacks are recorded, but not blocked | Look at [Ready to block?](replay-and-readiness.md), and then start to block |
| Requests get in when they cannot be checked | Turn off `Let requests through when inspection fails` |
| Nothing looks for attacks | Add rules, or go back to an earlier [configuration](configuration-and-history.md) that has them |
| An exception ends soon | Extend it if real visitors still need it |
| Anyone can open the sign-in page of this panel | Limit [remote access](../../configuration/server.md#remote-access) to your own addresses |

The check only sees what this server can see, so it cannot prove that there is no other way.

When the AI Advisor is on, `What should I do first?` puts the list [in order](ai-advisor-and-chat.md#ask-what-to-do-first).

## Servers

Choose Server, Servers. `This server works on its own` is all that most websites need. More servers help when one cannot handle all visitors, or when the site must stay up while a server is down.

With a cluster, the main server lists the others:

| State | Meaning |
|---|---|
| Up to date | It uses the newest settings |
| Uses older settings | It has not taken the last change yet |
| Not connected yet | No contact since this server started |
| Has a problem | The text says what is wrong |

You also see the last contact and the version of each server. On one of the others, the page says which main server it follows, and you change settings there. When the main server is away, the others keep protecting with their last settings.

You set up a cluster on the servers themselves, not in the panel. The page shows the commands for `Prepare this server` and `Add another server`. [Run several servers](../../configuration/cluster.md) has all steps. Several servers also need a PostgreSQL database for events.

---

Previous: [Configuration and history in the web panel](configuration-and-history.md) · Next: [Rule packages and feeds in the web panel](rule-packages-and-feeds.md)
