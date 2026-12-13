use super::*;
pub fn shell(active: &str, content: Markup) -> Html<String> {
    let nav = [
        ("/knowledge", "Thư viện"),
        ("/reflection", "Phản tư"),
        ("/principles", "Nguyên tắc của tôi"),
        ("/practice", "Luyện tập"),
    ];
    Html(html!{(maud::DOCTYPE) html lang="vi"{
 head{meta charset="utf-8";meta name="viewport" content="width=device-width, initial-scale=1";title{"Principles"} link rel="stylesheet" href="/style.css";script defer src="/app.js"{}}
 body{
 @if !active.is_empty(){
 a.skip href="#main"{"Đến nội dung"}
 header{a.logo href="/knowledge"{"Principles"} nav{@for (url,label) in nav {a.current[active==url] href=(url){(label)}}}
 details.menu{summary{"Cá nhân"} div{@for (url,label) in [("/me","Mục tiêu"),("/learning","Học hỏi"),("/organization","Tổ chức"),("/account","Tài khoản")] {a href=(url){(label)}} form method="post" action="/api/auth/signout"{button{"Đăng xuất"}}}}
 }
 }
 (content)
 }
 }}.into_string())
}
pub fn page(active: &str, title: &str, body: Markup) -> Html<String> {
    shell(
        active,
        html! {main id="main" tabindex="-1" {h1{(title)} (body)}},
    )
}
pub fn notice(msg: &str) -> Html<String> {
    shell(
        "",
        html! {main.login{a.logo href="/"{"Principles"} p role="alert"{(msg)}a href="/"{"Trở về trang chủ"}}},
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
