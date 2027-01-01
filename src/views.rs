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

/// Plain line icons, drawn in the color of the text around them.
pub fn icon(name: &str) -> Markup {
    let path = match name {
        "today" => "M4 6h16v14H4zM4 10.5h16M8.5 3.5v4M15.5 3.5v4M8.5 15l2.3 2.2 4.2-4.2",
        "profile" => {
            "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20c1.2-3.4 4-5 7.500-5s6.300 1.600 7.500 5"
        }
        "principles" => "M6.500 4h11v16l-5.500-4-5.500 4z",
        "library" => {
            "M12 6.500c-2-1.500-4.800-2-8-2v13.500c3.200 0 6 .5 8 2 2-1.500 4.800-2 8-2V4.500c-3.200 0-6 .5-8 2zM12 6.500V20"
        }
        "organization" => {
            "M9 11.500a3.500 3.500 0 1 0 0-7 3.500 3.500 0 0 0 0 7zM2.500 19.500c1-3.300 3.400-4.800 6.500-4.800s5.500 1.500 6.500 4.800M16 4.800a3.500 3.500 0 0 1 0 6.400M18 15.200c1.800.7 3 2.100 3.500 4.300"
        }
        "search" => "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4",
        _ => "M5 12h.01M12 12h.01M19 12h.01",
    };
    html! {svg.icon viewBox="0 0 24 24" aria-hidden="true"{path d=(path){}}}
}

pub fn logo(href: &str) -> Markup {
    html! {a.logo href=(href) aria-label="Principles"{"P" span{"rinciples"}}}
}

pub fn shell(active: &str, content: Markup) -> Html<String> {
    let nav = [
        ("/today", "today", say("Hôm nay", "Today")),
        ("/reflection", "profile", say("Phản tư", "Reflection")),
        ("/principles", "principles", say("Nguyên tắc", "Principles")),
        ("/knowledge", "library", say("Thư viện", "Library")),
        (
            "/organization",
            "organization",
            say("Tổ chức", "Organization"),
        ),
    ];
    let more = [
        ("/me", say("Mục tiêu", "Goals")),
        ("/learning", say("Học hỏi", "Learning")),
        ("/practice", say("Luyện tập", "Practice")),
        ("/account", say("Tài khoản", "Account")),
    ];
    Html(html!{(maud::DOCTYPE) html lang=(say("vi","en")){
 head{meta charset="utf-8";meta name="viewport" content="width=device-width, initial-scale=1";title{"Principles"} link rel="stylesheet" href=(STYLE_URL.as_str());script defer src=(SCRIPT_URL.as_str()){}}
 body.app[!active.is_empty()]{
 @if active.is_empty(){button.lang type="button" data-language{(say("English","Tiếng Việt"))}}
 @else{
 a.skip href="#main"{(say("Đến nội dung","Skip to content"))}
 header{(logo("/today"))
 nav{@for (url,name,label) in nav{a.current[active==url] aria-current=[(active==url).then_some("page")] href=(url){(icon(name))span{(label)}}}}
 details.menu{summary title=(say("Thêm","More")){(icon("more"))span{(say("Thêm","More"))}}
 div{@for (url,label) in more{a href=(url){(label)}}
 button type="button" data-language{(say("English","Tiếng Việt"))}
 form method="post" action="/api/auth/signout"{button{(say("Đăng xuất","Sign out"))}}}}
 }}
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

/// A search box with its name inside it.
pub fn search(label: &str) -> Markup {
    html! {label.search{(icon("search"))span.sr{(label)}input type="search" data-search placeholder=(label);}}
}

pub fn notice(msg: &str) -> Html<String> {
    shell(
        "",
        html! {main.login{(logo("/"))p role="alert"{(msg)}a href="/"{(say("Trở về trang chủ","Home"))}}},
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
