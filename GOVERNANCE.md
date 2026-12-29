# Governance

How decisions are made in Rakitra WAF, and who makes them.

## Roles

| Role | Who | What they do |
|---|---|---|
| User | Everyone who uses Rakitra WAF | Asks questions, reports bugs, and shares ideas |
| Contributor | Everyone whose work was accepted | Improves code, documentation, translations, or tests |
| Maintainer | The people listed below | Review and merge changes, handle security reports, and publish releases |

## Maintainers

| Name | GitHub | Area |
|---|---|---|
| Saipul Hidayat | [@ibnusurkati](https://github.com/ibnusurkati) | Everything, and lead maintainer |

[CODEOWNERS](.github/CODEOWNERS) says who is asked to review a change.

The maintainers also handle reports about the [Code of Conduct](CODE_OF_CONDUCT.md).

## Decisions

- **Small changes**, such as fixes and documentation, are decided in the pull request.
- **Large changes** start with an [issue](https://github.com/rakitra-apps/rakitra-waf/issues) before the code is written. Examples are a new dependency, a change to the configuration format or the API, and anything that makes the protection weaker.
- We look for agreement, and give reasons in public. When there is no agreement, the lead maintainer decides.
- Security problems are discussed in private until a fix is available. See the [security policy](SECURITY.md).

These come first when goals conflict:

1. Safety of the applications behind Rakitra WAF
2. Privacy of their visitors
3. Being easy to understand
4. New features

The [roadmap](ROADMAP.md) shows what comes next.

## Become a maintainer

Maintainers invite contributors who have done good work over a longer time, review with care, and treat others with respect. You may also ask. The present maintainers decide together.

A maintainer who has no more time can step down at any time. Someone who was not active for 6 months may be moved to a list of former maintainers, after being asked.

## License of contributions

Contributors keep the rights to their work and publish it under the [AGPL-3.0-only](LICENSE). There is no contributor license agreement (CLA), only the [sign-off](CONTRIBUTING.md#developer-certificate-of-origin).

## Change this document

Through a pull request that a maintainer approves, like every other change.
