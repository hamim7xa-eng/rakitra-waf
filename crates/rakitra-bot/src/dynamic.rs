// SPDX-License-Identifier: AGPL-3.0-only
//! Sends a page or script in a different form on every visit (AB-09). The browser undoes it, so
//! this hampers tools that read pages, and protects nothing from a browser.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use crate::token::hex;

/// A script expression that gives back `content`, which must be UTF-8.
fn expression(content: &[u8]) -> Option<String> {
    std::str::from_utf8(content).ok()?;
    let mut random = [0; 40];
    getrandom::fill(&mut random).ok()?;
    let (names, key) = random.split_at(8);
    let hidden: Vec<u8> = content
        .iter()
        .zip(key.iter().cycle())
        .map(|(byte, key)| byte ^ key)
        .collect();
    let names = hex(names);
    let (data, keys, bytes, index) = (
        format!("d{names}"),
        format!("k{names}"),
        format!("b{names}"),
        format!("i{names}"),
    );
    let key: Vec<String> = key.iter().map(u8::to_string).collect();
    Some(format!(
        "(function(){{var {data}=atob(\"{}\"),{keys}=[{}],{bytes}=new Uint8Array({data}.length);\
         for(var {index}=0;{index}<{data}.length;{index}++)\
         {bytes}[{index}]={data}.charCodeAt({index})^{keys}[{index}%{keys}.length];\
         return new TextDecoder().decode({bytes})}})()",
        BASE64_STANDARD.encode(hidden),
        key.join(",")
    ))
}

pub fn html(content: &[u8]) -> Option<Vec<u8>> {
    let page = expression(content)?;
    Some(
        format!(
            "<!doctype html><meta charset=\"utf-8\"><script>(function(t){{document.open();\
             document.write(t);document.close()}})({page})</script>\
             <noscript>This page needs JavaScript.</noscript>"
        )
        .into_bytes(),
    )
}

/// Only for classic scripts: a module cannot be run this way.
pub fn script(content: &[u8]) -> Option<Vec<u8>> {
    Some(format!("(0,eval)({});\n", expression(content)?).into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differs_every_time_and_hides_the_content() {
        let page = b"<h1>secret</h1>";
        let (first, second) = (html(page).unwrap(), html(page).unwrap());
        assert_ne!(first, second);
        assert!(!String::from_utf8(first).unwrap().contains("secret"));
        assert!(html(&[0xff, 0xfe]).is_none());
    }
}
