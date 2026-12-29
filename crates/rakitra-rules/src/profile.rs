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
    Symfony,
    Codeigniter,
    /// PHP without one of the others.
    Php,
    Joomla,
    Drupal,
    Magento,
    Nextjs,
    /// Node.js, and pages that are built with its tools.
    Node,
    Python,
    Rails,
    Spring,
    Aspnet,
    Api,
    /// Any other site.
    General,
}

/// End of the id, name, and a regular expression for the path.
type PathRule = (&'static str, &'static str, &'static str);
/// End of the id, name, field, and a regular expression for it.
type FieldRule = (&'static str, &'static str, &'static str, &'static str);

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
const SYMFONY: [PathRule; 2] = [
    (
        "symfony-internal",
        "Internal Symfony folders and files",
        r"(?i)^/(?:var/(?:log|cache)|vendor|config/(?:packages|secrets))/|^/(?:composer\.(?:json|lock)|symfony\.lock)$",
    ),
    (
        "symfony-profiler",
        "Symfony profiler and development page",
        r"(?i)/(?:_profiler|_wdt|app_dev\.php)(?:/|$)",
    ),
];
const CODEIGNITER: [PathRule; 1] = [(
    "codeigniter-internal",
    "Internal CodeIgniter folders and files",
    r"(?i)^/(?:application/(?:config|logs|cache|controllers|models)|system/(?:core|database|libraries)|writable/(?:logs|session|cache|debugbar)|app/config|vendor)/|^/(?:spark|composer\.(?:json|lock))$",
)];
const PHP: [PathRule; 2] = [
    (
        "php-internal",
        "Composer files and folders",
        r"(?i)^/vendor/|^/composer\.(?:json|lock)$",
    ),
    (
        "php-tools",
        "phpinfo, Adminer, and PHPUnit",
        r"(?i)/(?:phpinfo|adminer[^/]*)\.php$|/phpunit/.*/eval-stdin\.php$",
    ),
];
const JOOMLA: [PathRule; 4] = [
    (
        "joomla-config",
        "configuration.php and its copies",
        r"(?i)/configuration\.php[^/]*$",
    ),
    (
        "joomla-api",
        "Settings and users through the web API (CVE-2023-23752)",
        r"(?i)/api/index\.php/v1/(?:config/application|users)(?:/|$)",
    ),
    (
        "joomla-installer",
        "Joomla installer",
        r"(?i)/installation/index\.php$",
    ),
    (
        "joomla-upload-php",
        "PHP run from the image folder",
        r"(?i)^(?:/[^/]+)?/images/.*\.(?:php\d?|phtml|phar)(?:/|$)",
    ),
];
const DRUPAL: [PathRule; 3] = [
    (
        "drupal-config",
        "Drupal settings and private files",
        r"(?i)/sites/[^/]+/(?:settings[^/]*\.php[^/]*$|services\.yml$|private/)",
    ),
    (
        "drupal-upload-php",
        "PHP run from the upload folder",
        r"(?i)/sites/[^/]+/files/.*\.(?:php\d?|phtml|phar)(?:/|$)",
    ),
    (
        "drupal-installer",
        "Drupal installer and version file",
        r"(?i)/(?:core/)?install\.php$|/(?:core/)?changelog\.txt$",
    ),
];
const MAGENTO: [PathRule; 3] = [
    (
        "magento-config",
        "Magento settings, logs, and reports",
        r"(?i)/app/etc/|^(?:/pub)?/var/(?:log|report|export|backups|session)/|/errors/local\.xml$",
    ),
    (
        "magento-setup",
        "Setup pages and version",
        r"(?i)^/(?:pub/)?(?:setup/index\.php|downloader/|magento_version$)",
    ),
    (
        "magento-upload-php",
        "PHP run from the media folder",
        r"(?i)^/(?:pub/)?media/.*\.(?:php\d?|phtml|phar)(?:/|$)",
    ),
];
const NODE_FILES: PathRule = (
    "node-files",
    "Node.js project files",
    r"(?i)^/(?:package(?:-lock)?\.json|yarn\.lock|pnpm-lock\.yaml|ecosystem\.config\.[cm]?js|next\.config\.[cm]?[jt]s)$|^/\.(?:next|nuxt|output)/",
);
const NODE: [PathRule; 2] = [
    NODE_FILES,
    (
        "node-dev",
        "Vite development server (CVE-2025-30208)",
        r"^/@(?:fs|vite|id)/",
    ),
];
const NEXTJS: [PathRule; 2] = [
    NODE_FILES,
    (
        "nextjs-dev",
        "Next.js development server",
        r"^/__nextjs_|/_next/webpack-hmr$",
    ),
];
const PYTHON: [PathRule; 2] = [
    (
        "python-files",
        "Python source and SQLite files",
        r"(?i)^/(?:[^/]+/)?(?:settings|local_settings|manage|wsgi|asgi)\.py$|/__pycache__/|\.pyc$|\.sqlite3$",
    ),
    ("python-debug", "Django debug toolbar", r"/__debug__/"),
];
const RAILS: [PathRule; 2] = [
    (
        "rails-files",
        "Internal Rails files",
        r"(?i)^/config/(?:database\.yml|secrets\.yml|master\.key|credentials[./])|^/log/[^/]+\.log$|^/(?:gemfile(?:\.lock)?|rakefile|config\.ru)$",
    ),
    (
        "rails-debug",
        "Rails information and debug pages",
        r"^/rails/(?:info|mailers|conductor)(?:/|$)|/__web_console(?:/|$)",
    ),
];
const SPRING: [PathRule; 1] = [(
    "spring-actuator",
    "Actuator, H2 console, and Jolokia",
    r"(?i)/(?:actuator|h2-console|jolokia)(?:/|$)",
)];
const ASPNET: [PathRule; 2] = [
    (
        "aspnet-files",
        "Internal ASP.NET files",
        r"(?i)/(?:web(?:\.[^/]+)?\.config|global\.asax)$|^/bin/.+\.(?:dll|pdb)$|/(?:app_data|app_code)/",
    ),
    (
        "aspnet-debug",
        "Error log and trace pages",
        r"(?i)/(?:elmah|trace)\.axd(?:/|$)",
    ),
];
const API: [PathRule; 1] = [(
    "api-debug",
    "Debug and monitoring endpoints",
    r"(?i)/(?:actuator|debug/pprof|server-status|phpinfo\.php)(?:/|$)",
)];

impl Profile {
    pub const ALL: [Self; 16] = [
        Self::Wordpress,
        Self::Laravel,
        Self::Symfony,
        Self::Codeigniter,
        Self::Php,
        Self::Joomla,
        Self::Drupal,
        Self::Magento,
        Self::Nextjs,
        Self::Node,
        Self::Python,
        Self::Rails,
        Self::Spring,
        Self::Aspnet,
        Self::Api,
        Self::General,
    ];

    /// How it is written in the API and on the command line.
    pub fn id(self) -> &'static str {
        match self {
            Self::Wordpress => "wordpress",
            Self::Laravel => "laravel",
            Self::Symfony => "symfony",
            Self::Codeigniter => "codeigniter",
            Self::Php => "php",
            Self::Joomla => "joomla",
            Self::Drupal => "drupal",
            Self::Magento => "magento",
            Self::Nextjs => "nextjs",
            Self::Node => "node",
            Self::Python => "python",
            Self::Rails => "rails",
            Self::Spring => "spring",
            Self::Aspnet => "aspnet",
            Self::Api => "api",
            Self::General => "general",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Wordpress => "WordPress",
            Self::Laravel => "Laravel",
            Self::Symfony => "Symfony",
            Self::Codeigniter => "CodeIgniter",
            Self::Php => "PHP",
            Self::Joomla => "Joomla",
            Self::Drupal => "Drupal",
            Self::Magento => "Magento",
            Self::Nextjs => "Next.js",
            Self::Node => "Node.js",
            Self::Python => "Python",
            Self::Rails => "Ruby on Rails",
            Self::Spring => "Spring Boot",
            Self::Aspnet => "ASP.NET",
            Self::Api => "API",
            Self::General => "General site",
        }
    }

    /// The rules of the profile for one application.
    pub fn rules(self, app: &str) -> Vec<RuleConfig> {
        let paths: &[PathRule] = match self {
            Self::Wordpress => &WORDPRESS,
            Self::Laravel => &LARAVEL,
            Self::Symfony => &SYMFONY,
            Self::Codeigniter => &CODEIGNITER,
            Self::Php => &PHP,
            Self::Joomla => &JOOMLA,
            Self::Drupal => &DRUPAL,
            Self::Magento => &MAGENTO,
            Self::Nextjs => &NEXTJS,
            Self::Node => &NODE,
            Self::Python => &PYTHON,
            Self::Rails => &RAILS,
            Self::Spring => &SPRING,
            Self::Aspnet => &ASPNET,
            Self::Api => &API,
            Self::General => &[],
        };
        let fields: &[FieldRule] = match self {
            Self::Wordpress => &[(
                "wp-author",
                "Username lookup through ?author=",
                "param:author",
                r"^\d+$",
            )],
            Self::Codeigniter => &[(
                "codeigniter-debug",
                "CodeIgniter debug toolbar",
                "param:debugbar_time",
                r"^\d",
            )],
            Self::Drupal => &[(
                "drupal-form",
                "Code in form names (CVE-2018-7600)",
                "param:element_parents",
                "#",
            )],
            // Next.js only uses this header for requests to itself.
            Self::Nextjs => &[(
                "nextjs-middleware",
                "Skipping the middleware (CVE-2025-29927)",
                "header:x-middleware-subrequest",
                ".",
            )],
            Self::Python => &[(
                "python-debugger",
                "Werkzeug debugger",
                "param:__debugger__",
                ".",
            )],
            _ => &[],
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
        let paths = [HIDDEN]
            .into_iter()
            .chain(paths.iter().copied())
            .map(|(id, name, regex)| (id, name, "path", regex));
        let mut rules: Vec<_> = paths
            .chain(fields.iter().copied())
            .map(|(id, name, field, regex)| {
                let when = ConditionConfig {
                    field: Some(field.into()),
                    regex: Some(regex.into()),
                    ..ConditionConfig::default()
                };
                rule(id, name, when)
            })
            .collect();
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
        use Profile::*;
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
            (Symfony, "GET", "/_profiler/latest", "a-symfony-profiler"),
            (Symfony, "GET", "/var/log/prod.log", "a-symfony-internal"),
            (
                Codeigniter,
                "GET",
                "/writable/logs/log-2026-12-29.log",
                "a-codeigniter-internal",
            ),
            (
                Codeigniter,
                "GET",
                "/?debugbar_time=1766970000",
                "a-codeigniter-debug",
            ),
            (Php, "GET", "/phpinfo.php", "a-php-tools"),
            (Php, "GET", "/composer.lock", "a-php-internal"),
            (Joomla, "GET", "/configuration.php~", "a-joomla-config"),
            (
                Joomla,
                "GET",
                "/api/index.php/v1/config/application?public=true",
                "a-joomla-api",
            ),
            (Joomla, "GET", "/images/x.php", "a-joomla-upload-php"),
            (
                Drupal,
                "GET",
                "/sites/default/settings.local.php",
                "a-drupal-config",
            ),
            (
                Drupal,
                "GET",
                "/sites/default/files/x.php",
                "a-drupal-upload-php",
            ),
            (
                Drupal,
                "POST",
                "/user/register?element_parents=account/mail/%23value",
                "a-drupal-form",
            ),
            (Magento, "GET", "/app/etc/env.php", "a-magento-config"),
            (Magento, "GET", "/pub/media/x.phtml", "a-magento-upload-php"),
            (Nextjs, "GET", "/.next/BUILD_ID", "a-node-files"),
            (Node, "GET", "/package.json", "a-node-files"),
            (Node, "GET", "/@fs/etc/passwd?raw??", "a-node-dev"),
            (Python, "GET", "/app/settings.py", "a-python-files"),
            (Python, "GET", "/db.sqlite3", "a-python-files"),
            (
                Python,
                "GET",
                "/?__debugger__=yes&cmd=x",
                "a-python-debugger",
            ),
            (Rails, "GET", "/config/master.key", "a-rails-files"),
            (Rails, "GET", "/rails/info/routes", "a-rails-debug"),
            (Spring, "GET", "/actuator/heapdump", "a-spring-actuator"),
            (Spring, "GET", "/h2-console/", "a-spring-actuator"),
            (Aspnet, "GET", "/web.config", "a-aspnet-files"),
            (Aspnet, "GET", "/elmah.axd", "a-aspnet-debug"),
            (Api, "GET", "/actuator/env", "a-api-debug"),
            (Api, "TRACE", "/v1/a", "a-api-method"),
        ] {
            assert_eq!(matching(profile, method, target), [rule], "{target}");
        }
    }

    #[test]
    fn a_header_that_only_nextjs_sends_to_itself_is_noticed() {
        let headers = [("x-middleware-subrequest", b"middleware".as_slice())];
        let request = Request {
            method: "GET",
            path: b"/admin",
            headers: &headers,
            ..Request::default()
        };
        let rules = Profile::Nextjs.rules("a").into_iter();
        let found: Vec<_> = rules
            .filter(|rule| rule.try_on(&request).unwrap().location.is_some())
            .map(|rule| rule.id)
            .collect();
        assert_eq!(found, ["a-nextjs-middleware"]);
    }

    #[test]
    fn ids_are_the_ones_of_the_api() {
        for profile in Profile::ALL {
            assert_eq!(serde_json::to_value(profile).unwrap(), profile.id());
        }
    }

    #[test]
    fn profiles_leave_ordinary_requests_alone() {
        use Profile::*;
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
            (Symfony, &["/config/new", "/build/app.js", "/variants/log"]),
            (
                Codeigniter,
                &[
                    "/application/new",
                    "/system/status",
                    "/writable/uploads/a.jpg",
                ],
            ),
            (Php, &["/index.php", "/info/vendor/7"]),
            (
                Joomla,
                &[
                    "/installation/heating",
                    "/images/a.jpg",
                    "/index.php?option=com_users",
                ],
            ),
            (
                Drupal,
                &[
                    "/sites/default/files/a.jpg",
                    "/node/7?element_parents=field_image/widget/0",
                ],
            ),
            (
                Magento,
                &[
                    "/media/catalog/a.jpg",
                    "/static/version1/a.js",
                    "/setup-guide",
                ],
            ),
            (
                Nextjs,
                &[
                    "/_next/static/chunks/main.js",
                    "/_next/image?url=/a.png&w=64&q=75",
                ],
            ),
            (Node, &["/assets/index.js", "/@ana", "/manifest.json"]),
            (
                Python,
                &["/settings", "/static/admin/css/base.css", "/admin/login/"],
            ),
            (
                Rails,
                &["/rails/active_storage/blobs/a", "/config", "/log/new"],
            ),
            (Spring, &["/login", "/error"]),
            (
                Aspnet,
                &[
                    "/WebResource.axd?d=a",
                    "/Account/Login",
                    "/appsettings.json",
                ],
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
