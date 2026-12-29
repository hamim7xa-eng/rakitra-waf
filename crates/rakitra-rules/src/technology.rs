// SPDX-License-Identifier: AGPL-3.0-only
//! What applications are built with, under the names that people look for (EZ-08). Each one leads
//! to a profile. Those without weak spots of their own use the general one.

use crate::Profile;

#[derive(Debug, PartialEq, Eq)]
pub struct Technology {
    pub id: &'static str,
    pub title: &'static str,
    /// Other names that lead here.
    pub also: &'static str,
    pub profile: Profile,
    /// Shown before anybody searches.
    pub popular: bool,
    /// Any of these in the headers of an answer gives it away. In lower case.
    headers: &'static [&'static str],
    /// The same for the page.
    page: &'static [&'static str],
}

const fn new(id: &'static str, title: &'static str, profile: Profile) -> Technology {
    Technology {
        id,
        title,
        also: "",
        profile,
        popular: false,
        headers: &[],
        page: &[],
    }
}

impl Technology {
    const fn popular(mut self) -> Self {
        self.popular = true;
        self
    }

    const fn also(mut self, names: &'static str) -> Self {
        self.also = names;
        self
    }

    const fn headers(mut self, signs: &'static [&'static str]) -> Self {
        self.headers = signs;
        self
    }

    const fn page(mut self, signs: &'static [&'static str]) -> Self {
        self.page = signs;
        self
    }

    /// Guesses from the header lines, as `name: value`, and the start of the page. A site can
    /// hide or fake all of this, so people decide.
    pub fn recognize(headers: &str, page: &str) -> Option<&'static Self> {
        let (headers, page) = (headers.to_ascii_lowercase(), page.to_ascii_lowercase());
        let known = TECHNOLOGIES.iter().find(|technology| {
            technology.headers.iter().any(|sign| headers.contains(sign))
                || technology.page.iter().any(|sign| page.contains(sign))
        });
        // Laravel names its cookie after the application.
        let laravel = || headers.contains("xsrf-token=") && headers.contains("_session=");
        let named = |id| TECHNOLOGIES.iter().find(|technology| technology.id == id);
        match known {
            Some(found) if !matches!(found.id, "php" | "express") => Some(found),
            _ if laravel() => named("laravel"),
            Some(found) => Some(found),
            None if headers.contains("content-type: application/json") => named("api"),
            None => None,
        }
    }
}

/// In the order they are shown. The first one with a matching sign is the guess, so what others
/// are built on comes after them.
pub const TECHNOLOGIES: &[Technology] = &[
    new("wordpress", "WordPress", Profile::Wordpress)
        .popular()
        .also("woocommerce elementor divi")
        .headers(&["https://api.w.org/", "x-redirect-by: wordpress"])
        .page(&["/wp-content/", "/wp-includes/"]),
    new("laravel", "Laravel", Profile::Laravel)
        .popular()
        .also("filament livewire statamic inertia lumen php")
        .headers(&["laravel_session="])
        .page(&["wire:snapshot="]),
    new("nextjs", "Next.js", Profile::Nextjs)
        .popular()
        .also("react vercel node")
        .headers(&["x-powered-by: next.js"])
        .page(&["/_next/static/", "__next_data__"]),
    new("react", "React", Profile::Node)
        .popular()
        .also("vite remix create react app javascript"),
    new("vue", "Vue", Profile::Node)
        .popular()
        .also("vite javascript"),
    new("nuxt", "Nuxt", Profile::Node)
        .also("vue node")
        .page(&["/_nuxt/", "__nuxt"]),
    new("angular", "Angular", Profile::Node)
        .also("javascript typescript")
        .page(&["ng-version="]),
    new("svelte", "Svelte", Profile::Node)
        .also("sveltekit vite")
        .page(&["/_app/immutable/"]),
    new("astro", "Astro", Profile::Node).page(&["/_astro/", "content=\"astro v"]),
    new("django", "Django", Profile::Python)
        .popular()
        .also("python wagtail")
        .headers(&["csrftoken="])
        .page(&["csrfmiddlewaretoken"]),
    new("flask", "Flask", Profile::Python)
        .also("python werkzeug")
        .headers(&["server: werkzeug"]),
    new("fastapi", "FastAPI", Profile::Python)
        .also("python uvicorn starlette")
        .headers(&["server: uvicorn"]),
    new("rails", "Ruby on Rails", Profile::Rails)
        .popular()
        .also("ror")
        .page(&[
            "content=\"authenticity_token\"",
            "name=\"authenticity_token\"",
        ]),
    new("spring", "Spring Boot", Profile::Spring)
        .popular()
        .also("java kotlin")
        .page(&["whitelabel error page"]),
    new("aspnet", "ASP.NET", Profile::Aspnet)
        .popular()
        .also(".net core c# blazor iis umbraco")
        .headers(&[
            "x-powered-by: asp.net",
            "x-aspnet-version:",
            "asp.net_sessionid=",
            ".aspnetcore.",
        ])
        .page(&["name=\"__viewstate\""]),
    new("codeigniter", "CodeIgniter", Profile::Codeigniter)
        .popular()
        .also("ci3 ci4 php")
        .headers(&["ci_session="]),
    new("symfony", "Symfony", Profile::Symfony)
        .also("php shopware")
        .headers(&["x-debug-token:"]),
    new("joomla", "Joomla", Profile::Joomla)
        .also("php cms")
        .page(&["content=\"joomla!"]),
    new("drupal", "Drupal", Profile::Drupal)
        .also("php cms")
        .headers(&["x-generator: drupal", "x-drupal-cache:"])
        .page(&["data-drupal-"]),
    new("magento", "Magento", Profile::Magento)
        .also("adobe commerce openmage php shop")
        .headers(&["x-magento-"])
        .page(&["data-mage-init", "mage/cookies"]),
    new("prestashop", "PrestaShop", Profile::Php)
        .also("php shop")
        .headers(&["set-cookie: prestashop-"])
        .page(&["content=\"prestashop\""]),
    new("moodle", "Moodle", Profile::Php)
        .also("php lms school")
        .headers(&["moodlesession"]),
    new("nextcloud", "Nextcloud", Profile::Php)
        .also("owncloud php")
        .headers(&["oc_sessionpassphrase="]),
    new("odoo", "Odoo", Profile::Python)
        .also("erp python")
        .page(&["content=\"odoo\""]),
    new("ghost", "Ghost", Profile::Node)
        .also("blog node")
        .page(&["content=\"ghost "]),
    new("nestjs", "NestJS", Profile::Node).also("node typescript"),
    new("express", "Express", Profile::Node)
        .popular()
        .also("node nodejs javascript fastify koa hono strapi")
        .headers(&["x-powered-by: express"]),
    new("cakephp", "CakePHP", Profile::Php)
        .also("php")
        .headers(&["cakephp="]),
    new("yii", "Yii", Profile::Php).also("php"),
    new("php", "Plain PHP", Profile::Php)
        .popular()
        .also("native slim")
        .headers(&["phpsessid=", "x-powered-by: php"]),
    new("go", "Go", Profile::General).also("golang gin echo fiber"),
    new("rust", "Rust", Profile::General).also("axum actix rocket"),
    new("java", "Java", Profile::General)
        .also("jakarta tomcat quarkus micronaut struts")
        .headers(&["jsessionid="]),
    new("phoenix", "Phoenix", Profile::General)
        .also("elixir erlang")
        .page(&["data-phx-"]),
    new("html", "Plain HTML", Profile::General)
        .popular()
        .also("static css hugo jekyll eleventy landing page"),
    new("api", "Only an API", Profile::Api).popular().also(
        "rest graphql grpc json mobile app android ios flutter react native backend microservice",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn guess(headers: &str, page: &str) -> Option<&'static str> {
        Technology::recognize(headers, page).map(|technology| technology.id)
    }

    #[test]
    fn answers_give_away_what_an_application_is_built_with() {
        for (headers, page, id) in [
            (
                "",
                "<link href='/wp-content/themes/a/style.css'>",
                "wordpress",
            ),
            ("Set-Cookie: laravel_session=a", "", "laravel"),
            (
                "Set-Cookie: XSRF-TOKEN=a\nSet-Cookie: toko_session=b\nX-Powered-By: PHP/8.4",
                "",
                "laravel",
            ),
            ("X-Powered-By: Next.js", "", "nextjs"),
            (
                "X-Powered-By: Express",
                "<script src=/_next/static/a.js>",
                "nextjs",
            ),
            ("X-Powered-By: Express", "Hello", "express"),
            ("Set-Cookie: csrftoken=a", "", "django"),
            (
                "",
                "<meta name=\"csrf-param\" content=\"authenticity_token\">",
                "rails",
            ),
            ("", "<h1>Whitelabel Error Page</h1>", "spring"),
            ("X-Powered-By: ASP.NET", "", "aspnet"),
            (
                "Set-Cookie: ci_session=a\nX-Powered-By: PHP/8.3",
                "",
                "codeigniter",
            ),
            ("X-Generator: Drupal 11", "", "drupal"),
            ("Set-Cookie: PHPSESSID=a", "", "php"),
            ("Content-Type: application/json", "{}", "api"),
        ] {
            assert_eq!(guess(headers, page), Some(id), "{headers} {page}");
        }
        assert_eq!(
            guess("Server: nginx\nContent-Type: text/html", "<p>Hello"),
            None
        );
        // Text on a page is not a header.
        assert_eq!(
            guess("", "Remove X-Powered-By: Express from your answers"),
            None
        );
    }

    #[test]
    fn signs_and_names_can_be_found() {
        for (index, technology) in TECHNOLOGIES.iter().enumerate() {
            let signs = technology.headers.iter().chain(technology.page);
            for text in signs.chain([&technology.also]) {
                assert_eq!(*text, text.to_ascii_lowercase());
            }
            let others = &TECHNOLOGIES[index + 1..];
            assert!(others.iter().all(|other| other.id != technology.id));
        }
    }
}
