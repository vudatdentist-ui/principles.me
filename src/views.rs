use super::*;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

pub const CSS: &str = include_str!("style.css");
pub const JS: &str = include_str!("app.js");
pub static STYLE_URL: LazyLock<String> =
    LazyLock::new(|| format!("/style-{:x}.css", Sha256::digest(CSS)));
pub static SCRIPT_URL: LazyLock<String> =
    LazyLock::new(|| format!("/app-{:x}.js", Sha256::digest(JS)));

tokio::task_local! {pub static EN:bool;}
pub fn say(vi: &'static str, en: &'static str) -> &'static str {
    if EN.try_with(|v| *v).unwrap_or(false) {
        en
    } else {
        vi
    }
}

pub fn shell(active: &str, content: Markup) -> Html<String> {
    let nav = [
        ("/today", say("Hôm nay", "Today")),
        ("/principles", say("Nguyên tắc", "Principles")),
        ("/knowledge", say("Thư viện", "Library")),
    ];
    Html(html!{(maud::DOCTYPE) html lang=(say("vi","en")){
 head{meta charset="utf-8";meta name="viewport" content="width=device-width, initial-scale=1";title{"Principles"} link rel="stylesheet" href=(STYLE_URL.as_str());script defer src=(SCRIPT_URL.as_str()){}}
 body{
 @if !active.is_empty(){
 a.skip href="#main"{(say("Đến nội dung","Skip to content"))}
 header{a.logo href="/today"{"Principles"} nav{@for (url,label) in nav {a.current[active==url] href=(url){(label)}}}
 details.menu{summary{(say("Cá nhân","Personal"))} div{button.secondary type="button" data-language{(say("English","Tiếng Việt"))}@for (url,label) in [("/organization",say("Tổ chức","Organization")),("/reflection",say("Phản tư","Reflection")),("/me",say("Mục tiêu","Goals")),("/learning",say("Học hỏi","Learning")),("/practice",say("Luyện tập","Practice")),("/account",say("Tài khoản","Account"))] {a href=(url){(label)}} form method="post" action="/api/auth/signout"{button{(say("Đăng xuất","Sign out"))}}}}
 }
 }
 @if active.is_empty(){button.lang type="button" data-language{(say("English","Tiếng Việt"))}}
 (content)
 }
 }}.into_string())
}

pub fn page(active: &str, title: &str, body: Markup) -> Html<String> {
    bare(active, html! {h1{(title)} (body)})
}

/// The navigation already names this page, so its title is only for screen readers.
pub fn quiet(active: &str, title: &str, body: Markup) -> Html<String> {
    bare(active, html! {h1.sr{(title)} (body)})
}

pub fn bare(active: &str, body: Markup) -> Html<String> {
    shell(active, html! {main id="main" tabindex="-1" {(body)}})
}

/// One entry of a record. The label shares a line with its text at the same size.
pub fn line(label: &str, text: impl maud::Render) -> Markup {
    html! {div.line{b{(label)} div{(text)}}}
}

/// The same for lists and forms, which need the full width on a phone.
pub fn group(label: &str, content: Markup) -> Markup {
    html! {div.line.wide{b{(label)} div{(content)}}}
}

/// A title and its text read as one paragraph.
pub fn lead(before: &str, title: &str, text: &str) -> Markup {
    let stop = title.ends_with(char::is_alphanumeric) && !text.is_empty();
    html! {div.lead{@if !before.is_empty(){(before)": "}h2{(title)@if stop{"."}}@if !text.is_empty(){" "(text)}}}
}

pub fn notice(msg: &str) -> Html<String> {
    shell(
        "",
        html! {main.login{a.logo href="/"{"Principles"} p role="alert"{(msg)}a href="/"{(say("Trở về trang chủ","Home"))}}},
    )
}

pub fn field(key: &str, label: &str) -> Markup {
    html! {label{(label)input name=(key) required;}}
}

pub fn area(key: &str, label: &str, value: &str, max: usize) -> Markup {
    html! {label{(label)textarea name=(key) required rows="4" maxlength=(max){"\n"(value)}}}
}

pub fn hidden(key: &str, value: impl ToString) -> Markup {
    html! {input type="hidden" name=(key) value=(value.to_string());}
}

pub fn button(label: &str) -> Markup {
    html! {button type="submit"{(label)}}
}

pub fn record(row: &Row) -> Markup {
    html! {(hidden("id",row.get::<_,Uuid>("id")))}
}
