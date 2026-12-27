// SPDX-License-Identifier: AGPL-3.0-only
//! The pages that visitors see from the challenge, the gate and the waiting room. They load
//! nothing from elsewhere, except the script of a CAPTCHA provider.

use rakitra_rules::{CaptchaProvider, GateKind};

/// Where the pages send their answers. The application never sees these paths.
pub(crate) const PREFIX: &[u8] = b"/.rakitra-waf/";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page(title: &str, head: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"id\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex\">{head}<title>{title}</title>\
         <style>body{{font-family:system-ui,sans-serif;max-width:24rem;margin:15vh auto;\
         padding:0 1rem;line-height:1.5}}input,button{{box-sizing:border-box;width:100%;\
         padding:.6rem;margin:.25rem 0;font:inherit}}</style></head><body><h1>{title}</h1>\
         {body}</body></html>\n"
    )
}

const SOLVER: &str = r#"
function sha(m){var K=[0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
var H=[0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
var l=m.length,n=((l+8>>6)+1)*16,w=new Array(n).fill(0),x=new Array(64),i,j;
for(i=0;i<l;i++)w[i>>2]|=m.charCodeAt(i)<<24-i%4*8;
w[l>>2]|=128<<24-l%4*8;w[n-1]=l*8;
for(j=0;j<n;j+=16){var a=H[0],b=H[1],c=H[2],d=H[3],e=H[4],f=H[5],g=H[6],h=H[7];
for(i=0;i<64;i++){if(i<16)x[i]=w[j+i]|0;else{var s=x[i-15],t=x[i-2];x[i]=((s>>>7|s<<25)^(s>>>18|s<<14)^s>>>3)+x[i-7]+((t>>>17|t<<15)^(t>>>19|t<<13)^t>>>10)+x[i-16]|0}
var T=h+((e>>>6|e<<26)^(e>>>11|e<<21)^(e>>>25|e<<7))+(e&f^~e&g)+K[i]+x[i]|0,U=((a>>>2|a<<30)^(a>>>13|a<<19)^(a>>>22|a<<10))+(a&b^a&c^b&c)|0;
h=g;g=f;f=e;e=d+T|0;d=c;c=b;b=a;a=T+U|0}
H=[H[0]+a|0,H[1]+b|0,H[2]+c|0,H[3]+d|0,H[4]+e|0,H[5]+f|0,H[6]+g|0,H[7]+h|0]}
return H}
function solve(){var f=document.getElementById('f'),c=f.elements.challenge.value,bits=Number(f.dataset.bits),n=0;
(function step(){for(var end=n+2000;n<end;n++)if(Math.clz32(sha(c+':'+n)[0]>>>0)>=bits){f.elements.solution.value=n;f.submit();return}setTimeout(step,0)})()}
"#;

/// Asks for proof of work, or for the CAPTCHA of a provider when one is given.
pub(crate) fn challenge(
    challenge: &str,
    bits: u32,
    back: &str,
    captcha: Option<(CaptchaProvider, &str)>,
) -> String {
    let (widget, start) = match captcha {
        None => (String::new(), "solve()".to_owned()),
        Some((provider, site_key)) => {
            let (class, script) = match provider {
                CaptchaProvider::Turnstile => (
                    "cf-turnstile",
                    "https://challenges.cloudflare.com/turnstile/v0/api.js",
                ),
                CaptchaProvider::Hcaptcha => ("h-captcha", "https://js.hcaptcha.com/1/api.js"),
                CaptchaProvider::Recaptcha => {
                    ("g-recaptcha", "https://www.google.com/recaptcha/api.js")
                }
            };
            let widget = format!(
                "<div class=\"{class}\" data-sitekey=\"{}\" data-callback=\"done\"></div>\
                 <button>Continue</button>\
                 <script src=\"{script}\" async defer onerror=\"offline()\"></script>",
                escape(site_key)
            );
            // The server checks itself whether the provider is unreachable.
            let start = "window.done=function(){document.getElementById('f').submit()}".to_owned();
            (widget, start)
        }
    };
    let offline = "function offline(){fetch('/.rakitra-waf/probe',{method:'POST'})\
                   .then(function(r){if(r.status===200)location.reload()})}";
    let body = format!(
        "<p>One moment, we are checking your browser.</p>\
         <form id=\"f\" method=\"post\" action=\"/.rakitra-waf/challenge\" data-bits=\"{bits}\">\
         <input type=\"hidden\" name=\"challenge\" value=\"{}\">\
         <input type=\"hidden\" name=\"solution\">\
         <input type=\"hidden\" name=\"back\" value=\"{}\">{widget}</form>\
         <noscript><p>This page needs JavaScript.</p></noscript>\
         <script>{SOLVER}{offline}\n{start}</script>",
        escape(challenge),
        escape(back),
    );
    page("Checking your browser", "", &body)
}

pub(crate) fn login(kind: GateKind, back: &str, failed: bool) -> String {
    let problem = if failed {
        "<p role=\"alert\">Wrong name or password.</p>"
    } else {
        ""
    };
    let name = if kind == GateKind::Ldap {
        "<label>Username<input name=\"username\" autocomplete=\"username\" required></label>"
    } else {
        ""
    };
    let body = format!(
        "{problem}<form method=\"post\" action=\"/.rakitra-waf/login\">\
         <input type=\"hidden\" name=\"back\" value=\"{}\">{name}\
         <label>Password<input type=\"password\" name=\"password\" \
         autocomplete=\"current-password\" required></label><button>Sign in</button></form>",
        escape(back)
    );
    page("Sign in", "", &body)
}

pub(crate) fn waiting(place: usize) -> String {
    let body = format!(
        "<p>The site is busy. You are number {place} in line.</p>\
         <p>This page reloads by itself. Please keep it open.</p>"
    );
    page(
        "Please wait",
        "<meta http-equiv=\"refresh\" content=\"10\">",
        &body,
    )
}

pub(crate) fn message(title: &str, text: &str) -> String {
    page(title, "", &format!("<p>{}</p>", escape(text)))
}

/// Only an address on this site may be returned to.
pub(crate) fn safe_back(back: &str) -> &str {
    let elsewhere = back.starts_with("//") || back.contains('\\');
    if back.starts_with('/') && !elsewhere && !back.chars().any(char::is_control) {
        back
    } else {
        "/"
    }
}
