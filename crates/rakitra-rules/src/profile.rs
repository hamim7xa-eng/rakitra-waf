// SPDX-License-Identifier: AGPL-3.0-only
//! Rules for common kinds of applications (EZ-08). They are written to the configuration like any
//! other rule, so people see them and can change them. They start by only recording.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::config::{ModeName, RuleAction, RuleConfig};
use crate::custom::ConditionConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Wordpress,
    Laravel,
    Api,
    /// Any other site.
    General,
}

/// End of the id, name, and a regular expression for the path.
type PathRule = (&'static str, &'static str, &'static str);

/// Files that belong to the server or the developers, not to visitors.
const HIDDEN: PathRule = (
    "secret-files",
    "Secret and backup files",
    r"(?i)/\.(?:env|git|svn|hg|aws|ssh|htpasswd|DS_Store)(?:[./]|$)|\.(?:sql|bak|old|swp)(?:\.(?:gz|zip))?$",
);
const WORDPRESS: [PathRule; 4] = [
    (
        "wp-config",
        "wp-config.php copies and debug logs",
        r"(?i)/wp-config[^/]*$|/wp-content/debug\.log$",
    ),
    (
        "wp-upload-php",
        "PHP run from the upload folder",
        r"(?i)/wp-content/uploads/.*\.(?:php\d?|phtml|phar)(?:/|$)",
    ),
    (
        "wp-includes",
        "Internal WordPress PHP opened directly",
        r"(?i)/wp-includes/.+\.php$|/wp-admin/includes/",
    ),
    (
        "wp-xmlrpc",
        "XML-RPC, often used to guess passwords",
        r"(?i)/xmlrpc\.php$",
    ),
];
const LARAVEL: [PathRule; 3] = [
    (
        "laravel-internal",
        "Internal Laravel folders and files",
        r"(?i)^/(?:storage/(?:logs|framework)|bootstrap/cache|vendor)/|^/(?:artisan|composer\.(?:json|lock))$",
    ),
    (
        "laravel-ignition",
        "Ignition debug page (CVE-2021-3129)",
        r"(?i)/_ignition/",
    ),
    (
        "laravel-debugbar",
        "Debugbar and Telescope",
        r"(?i)/(?:_debugbar|telescope)(?:/|$)",
    ),
];
const API: [PathRule; 1] = [(
    "api-debug",
    "Debug and monitoring endpoints",
    r"(?i)/(?:actuator|debug/pprof|server-status|phpinfo\.php)(?:/|$)",
)];

impl Profile {
    pub const ALL: [Self; 4] = [Self::Wordpress, Self::Laravel, Self::Api, Self::General];

    pub fn title(self) -> &'static str {
        match self {
            Self::Wordpress => "WordPress",
            Self::Laravel => "Laravel",
            Self::Api => "API",
            Self::General => "General site",
        }
    }

    /// The rules of the profile for one application.
    pub fn rules(self, app: &str) -> Vec<RuleConfig> {
        let paths: &[PathRule] = match self {
            Self::Wordpress => &WORDPRESS,
            Self::Laravel => &LARAVEL,
            Self::Api => &API,
            Self::General => &[],
        };
        let rule = |id: &str, name: &str, when: ConditionConfig| RuleConfig {
            id: format!("{app}-{id}"),
            name: name.into(),
            when: Some(when),
            mode: ModeName::Detect,
            action: RuleAction::Score,
            apps: vec![app.into()],
            upload: None,
            note: Some(format!("Profile {}", self.title())),
            ..RuleConfig::example()
        };
        let mut rules: Vec<_> = [HIDDEN]
            .iter()
            .chain(paths)
            .map(|(id, name, regex)| {
                let when = ConditionConfig {
                    field: Some("path".into()),
                    regex: Some((*regex).into()),
                    ..ConditionConfig::default()
                };
                rule(id, name, when)
            })
            .collect();
        if self == Self::Wordpress {
            let when = ConditionConfig {
                field: Some("param:author".into()),
                regex: Some(r"^\d+$".into()),
                ..ConditionConfig::default()
            };
            rules.push(rule("wp-author", "Username lookup through ?author=", when));
        }
        if self == Self::Api {
            let known = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
            let when = ConditionConfig {
                not: Some(Box::new(ConditionConfig {
                    field: Some("method".into()),
                    one_of: Some(known.map(Into::into).into()),
                    ..ConditionConfig::default()
                })),
                ..ConditionConfig::default()
            };
            rules.push(rule("api-method", "Unusual method", when));
        }
        rules
    }
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Request;

    use super::*;

    fn matching(profile: Profile, method: &str, target: &str) -> Vec<String> {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let request = Request {
            method,
            path: path.as_bytes(),
            query: Some(query.as_bytes()),
            ..Request::default()
        };
        let rules = profile.rules("a").into_iter();
        rules
            .filter(|rule| rule.try_on(&request).unwrap().location.is_some())
            .map(|rule| rule.id)
            .collect()
    }

    #[test]
    fn profiles_know_what_visitors_have_no_business_with() {
        use Profile::{Api, General, Laravel, Wordpress};
        for (profile, method, target, rule) in [
            (General, "GET", "/.env", "a-secret-files"),
            (General, "GET", "/.git/config", "a-secret-files"),
            (General, "GET", "/db.sql.gz", "a-secret-files"),
            (Wordpress, "GET", "/wp-config.php~", "a-wp-config"),
            (
                Wordpress,
                "GET",
                "/blog/wp-content/uploads/2026/x.php",
                "a-wp-upload-php",
            ),
            (Wordpress, "GET", "/wp-includes/user.php", "a-wp-includes"),
            (Wordpress, "POST", "/xmlrpc.php", "a-wp-xmlrpc"),
            (Wordpress, "GET", "/?author=1", "a-wp-author"),
            (
                Laravel,
                "GET",
                "/storage/logs/laravel.log",
                "a-laravel-internal",
            ),
            (
                Laravel,
                "POST",
                "/_ignition/execute-solution",
                "a-laravel-ignition",
            ),
            (Api, "GET", "/actuator/env", "a-api-debug"),
            (Api, "TRACE", "/v1/a", "a-api-method"),
        ] {
            assert_eq!(matching(profile, method, target), [rule], "{target}");
        }
    }

    #[test]
    fn profiles_leave_ordinary_requests_alone() {
        use Profile::{Api, General, Laravel, Wordpress};
        for (profile, targets) in [
            (
                Wordpress,
                &[
                    "/",
                    "/wp-admin/post.php?post=1&action=edit",
                    "/wp-includes/js/jquery/jquery.min.js",
                    "/wp-content/uploads/2026/photo.jpg",
                    "/wp-json/wp/v2/posts?author=ana",
                    "/wp-login.php",
                    "/environment",
                ][..],
            ),
            (
                Laravel,
                &["/storage/photo.jpg", "/build/assets/app.js", "/vendor-ours"],
            ),
            (Api, &["/v1/debug", "/v1/orders/7"]),
            (General, &["/.well-known/security.txt", "/git/guide"]),
        ] {
            for target in targets {
                assert_eq!(matching(profile, "GET", target), [""; 0], "{target}");
            }
        }
    }
}
