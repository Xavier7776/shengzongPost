use super::*;

// The note title itself may include an issue date. Keep it intact and visually
// distinguish it from the last edit time, which comes from the database.
fn issue_title(name: &str) -> Markup {
    if let Some((base, date)) = name.rsplit_once('·')
        && !base.trim().is_empty()
        && chrono::NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d").is_ok()
    {
        return html! {(base.trim_end())em{" · "(date.trim())}};
    }
    html! {(name)}
}

fn date_label(updated: &str) -> String {
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(updated) else {
        return String::new();
    };
    let date = parsed.with_timezone(&Utc) + Span::hours(8);
    let year = if date.year() == (Utc::now() + Span::hours(8)).year() {
        String::new()
    } else {
        format!("{}年", date.year())
    };
    format!("{year}{}月{}日", date.month(), date.day())
}

fn folder_name(path: &str) -> &str {
    if path.is_empty() {
        "全部笔记"
    } else {
        path.rsplit(" / ").next().unwrap_or(path)
    }
}

pub(super) fn brand() -> Markup {
    html! {svg class="mountains" viewBox="0 0 52 32" aria-hidden="true"{
        path fill="#7da9ff" d="M0 29 13 11 25 29Z M26 29 40 12 52 29Z"{}
        path fill="#154ffa" d="M0 29 13 11 17 16 27 2 46 29 36 29 26 15 16 29 9 29 14 21 12 18 4 29Z"{}
        path fill="#4c83fe" d="M27 2 46 29 39 29 27 14Z"{}
    }}
}
pub(super) fn trail(path: &str) -> Markup {
    html! {nav.libraryTrail aria-label="当前位置"{
        a href="/notes?list"{"笔记管理"}
        @if let Some((parent,_))=path.rsplit_once(" / "){
            span{(parent)}
        }
        strong aria-current="page"{(folder_name(path))}
    }}
}

pub(super) fn render(items: &[Value], folder: &str) -> Markup {
    let listed: Vec<_> = items
        .iter()
        .filter(|n| folder.is_empty() || field(n, "folder") == folder)
        .collect();
    let create = format!("/notes?new&folder={}", layout::segment(folder));
    html! {
        div.notebookList{
            section.shelfBanner aria-labelledby="library-heading"{
                h1 id="library-heading"{(folder_name(folder))}
                p{(icon("file-text",""))(listed.len())" 篇笔记"
                    @if let Some(latest)=listed.first(){i{"·"}"最近更新 "(date_label(field(latest,"updated")))}
                }
            }
            div.shelfTools{
                label.shelfFilter{
                    (icon("search",""))
                    input type="search" maxlength="160" id="library-filter" autocomplete="off"
                        aria-label="搜索笔记标题和正文" placeholder=(if folder.is_empty(){"搜索全部笔记"}else{"搜索当前目录"});
                }
                label.shelfOrder{
                    select id="library-order" aria-label="笔记排序"{
                        option value="recent"{"最近编辑"}
                        option value="oldest"{"最早编辑"}
                        option value="name"{"标题排序"}
                    }
                    (icon("chevron-down",""))
                }
                div.shelfViews role="group" aria-label="显示方式"{
                    @for (mode,label,symbol) in [("list","列表视图","list"),("grid","网格视图","layout-grid")]{
                        button type="button" data-note-view=(mode) title=(label) aria-label=(label) aria-pressed=(mode=="list"){(icon(symbol,""))}
                    }
                }
            }
            div id="note-results" data-view="list"{
                @for (index,n) in listed.iter().enumerate(){
                    @let id=field(n,"id");
                    @let href=format!("/notes?id={id}");
                    @let updated=field(n,"updated");
                    @let preview=field(n,"preview").split_whitespace().collect::<Vec<_>>().join(" ");
                    div.shelfNote data-entry=(id) data-rank=(index){
                        a.noteLink href=(href) title=(title(n)){
                            span.noteGlyph{(icon("file-text",""))}
                            span.noteLines{
                                strong{(issue_title(title(n)))}
                                span.notePreview{
                                    @if folder.is_empty()&&!field(n,"folder").is_empty(){b{(field(n,"folder"))}}
                                    span data-summary-text=""{(if !preview.is_empty(){&preview}else if n["cover"].is_string(){"图片笔记"}else{"暂无正文"})}
                                    span data-excerpt="" hidden{}
                                }
                            }
                            time datetime=(updated){(icon("clock",""))(date_label(updated))}
                        }
                        details.noteMore{
                            summary title="更多操作" aria-label=(format!("{}，更多操作",title(n))){(icon("ellipsis",""))}
                            div.noteMenu{
                                a href=(href) target="_blank" rel="noopener"{(icon("arrow-up-right",""))"新标签页打开"}
                                button type="button" data-link-copy=(href){(icon("copy",""))"复制链接"}
                            }
                        }
                    }
                }
            }
            div.shelfEmpty id="note-empty" hidden[!listed.is_empty()]{
                (icon("notebook-pen",""))
                h2{"这里还没有笔记"}
                a.primary href=(create){(icon("plus",""))"新建笔记"}
            }
            div.shelfEmpty id="no-note-match" hidden{
                (icon("search",""))h2{"未找到匹配的笔记"}
                button id="reset-note-search"{"清空搜索"}
            }
            p id="note-status" role="status" aria-live="polite"{}
        }
    }
}
