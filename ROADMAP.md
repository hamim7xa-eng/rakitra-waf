# Roadmap

What we plan for Rakitra WAF, in order. There are no dates, because safety comes before speed. Plans can change, and the [changelog](CHANGELOG.md) says what is really there.

## Where we are

Version 1.0 is the first release. Every required feature has a test or a report, but it has not run for a long time on real servers. [Progress](xtask/PROGRESS.md) has the details and the measurements.

## Next

- Try it for a longer time on real servers, and in front of real applications
- Have more new people install it, and repair what they stumble over
- Try it with the real services of Telegram, Discord, Prometheus, a SIEM, and sign-in providers
- Have native speakers read the translations of the panel
- Repeat the speed tests on rented and physical servers
- Close the [gaps in the detection](docs/development/architecture.md#detection) that matter most
- Test PostgreSQL and larger clusters more
- Longer tests with random input

## Ideas for later

Not decided. Tell us in the [Discussions](https://github.com/rakitra-apps/rakitra-waf/discussions) what you need.

- An outside security audit. It has not been done
- Response rules of the OWASP Core Rule Set
- Login locks, tokens, and the queue shared between servers, not only rate limits
- Searching for accounts and limiting groups with LDAP
- Showing how many visitors a rate limit would stop, before it is turned on

## What we do not plan

- Protection against attacks that fill your internet connection (volumetric DDoS). That has to happen in front of your server
- A paid version with more functions

## Help

Pick something from this list, and open an [issue](https://github.com/rakitra-apps/rakitra-waf/issues) before you start on something large. [CONTRIBUTING.md](CONTRIBUTING.md) explains how.
