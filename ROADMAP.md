# Roadmap

What we plan for Rakitra WAF, in order. There are no dates, because safety comes before speed. Plans can change, and the [changelog](CHANGELOG.md) says what is really there.

## Where we are

Rakitra WAF is in pre-alpha. The planned features work in tests on developer machines, but have not been proven on real servers. [Progress](xtask/PROGRESS.md) has the details and the measurements.

## Now: the first public alpha

- Make the official release key, and publish the first signed release, with packages for `apt`, `dnf`, and `apk`, and an image
- Have new people install it and protect a first application, in less than 15 minutes
- Try it with real services: Let's Encrypt, Telegram, Discord, Prometheus, and a SIEM
- Have native speakers read the translations of the panel

## Next: beta

- Try it for a longer time on real servers, and in front of real applications
- Repeat the speed tests on rented and physical servers
- Close the [gaps in the detection](docs/development/architecture.md#detection) that matter most
- Test PostgreSQL and larger clusters more
- Prove every feature in [features.toml](xtask/features.toml) with a test or a report

## Version 1.0

- Longer tests with random input
- Every required feature is done. The release tool refuses version 1.0.0 before that
- A promise that the configuration format and the API stay compatible

## Ideas for later

Not decided. Tell us in the [Discussions](https://github.com/rakitra-apps/rakitra-waf/discussions) what you need.

- An outside security audit. It has not been done, and version 1.0 does not wait for it
- Response rules of the OWASP Core Rule Set
- Login locks, tokens, and the queue shared between servers, not only rate limits
- Searching for accounts and limiting groups with LDAP
- Showing how many visitors a rate limit would stop, before it is turned on

## What we do not plan

- Protection against attacks that fill your internet connection (volumetric DDoS). That has to happen in front of your server
- A paid version with more functions

## Help

Pick something from this list, and open an [issue](https://github.com/rakitra-apps/rakitra-waf/issues) before you start on something large. [CONTRIBUTING.md](CONTRIBUTING.md) explains how.
