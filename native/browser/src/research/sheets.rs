use super::*;
mod controls;
#[cfg(feature = "spreadsheet")]
mod formula;
mod merge;
pub use controls::init;
const ROWS: u64 = 40;
const COLS: u64 = 26;
type Spills = std::collections::HashMap<String, std::collections::HashMap<(u64, u64), String>>;
#[derive(Default)]
struct Book {
    snapshot: Value,
    spills: Spills,
    rev: u64,
    id: String,
    row: u64,
    col: u64,
    extent: Option<(u64, u64)>,
    selecting: Option<i32>,
    version: u64,
    busy: bool,
    pos: (u64, u64),
    undo: Vec<(Value, String)>,
    redo: Vec<(Value, String)>,
    pending: bool,
    saved: u64,
}
thread_local! {static BOOK:RefCell<Book>=RefCell::new(Book::default());}
pub fn load() {
    if BOOK.with_borrow(|b| b.busy || !b.snapshot.is_null()) {
        return;
    }
    BOOK.with_borrow_mut(|b| b.busy = true);
    task(async {
        let data = request("workbook", "GET", Value::Null).await;
        BOOK.with_borrow_mut(|b| b.busy = false);
        let v = data?;
        let w = &v["workbook"];
        let snap = if w.is_null() {
            json!({"id":"research","name":"研究表格","sheetOrder":["sheet1"],"sheets":{"sheet1":{"id":"sheet1","name":"工作表1","rowCount":100,"columnCount":26,"cellData":{}}}})
        } else {
            w["snapshot"].clone()
        };
        let id = snap["sheetOrder"][0].as_str().ok_or("表格无效")?.to_owned();
        BOOK.set(Book {
            snapshot: snap,
            rev: w["revision"].as_u64().unwrap_or_default(),
            id,
            ..Book::default()
        });
        BOOK.with_borrow_mut(controls::recalc);
        draw();
        Ok(())
    })
}
fn label(mut col: u64) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (col % 26) as u8) as char);
        if col < 26 {
            return out;
        }
        col = col / 26 - 1;
    }
}
fn draw() {
    // Replacing a focused cell fires focusout synchronously, which also borrows BOOK.
    if let Some(i) = doc()
        .active_element()
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .filter(|i| i.has_attribute("data-r"))
    {
        let _ = i.blur();
    }
    BOOK.with_borrow(|b|{
 if b.snapshot.is_null(){return}
 let sheet=&b.snapshot["sheets"][&b.id];
 let start=b.col;
 let end=(start+COLS).min(sheet["columnCount"].as_u64().unwrap_or_default());
 let last=(b.row+ROWS).min(sheet["rowCount"].as_u64().unwrap_or_default());
 find("#sheets").unwrap().set_inner_html(&html!{
 @for key in b.snapshot["sheetOrder"].as_array().into_iter().flatten().filter_map(Value::as_str){
 button data-task="sheet" data-key=(key) aria-pressed=(b.id==key){(b.snapshot["sheets"][key]["name"].as_str().unwrap_or(key))}
 }
 }.into_string());
 let merged=merge::visible(sheet,merge::Rect::new((b.row,start),(last.saturating_sub(1),end.saturating_sub(1))));
 find("#cells").unwrap().set_inner_html(&html!{
 table{thead{tr{th{}@for c in start..end{th{(label(c))}}}}
 tbody{@for r in b.row..last{tr{th{(r+1)}
 @for c in start..end{
 @if let Some(((r,c),h,w))=merged.get(&(r,c)).copied().unwrap_or(Some(((r,c),1,1))){
 @let cell=&sheet["cellData"][r.to_string()][c.to_string()];
 @let spill=b.spills.get(&b.id).and_then(|a|a.get(&(r,c)));
 @let locked=spill.is_some()||controls::locked(cell);
 @let value=spill.cloned().unwrap_or_else(||controls::display(cell));
 @let style=controls::style(&b.snapshot,cell);
 td rowspan=(h) colspan=(w){input data-r=(r) data-c=(c) aria-label=(format!("{}{}",label(c),r+1)) readonly[locked] value=(value) style=(style);}}
 }
 }}}
 }
 }.into_string());
 controls::bar(b);merge::highlight(b);
 })
}
pub fn switch(a: &str, e: &Element) {
    if controls::command(a) {
        return;
    }
    BOOK.with_borrow_mut(|b| {
        let sheet = &b.snapshot["sheets"][&b.id];
        match a {
            "sheet" => {
                if let Some(k) = e.get_attribute("data-key")
                    && !b.snapshot["sheets"][&k].is_null()
                {
                    b.id = k;
                    b.row = 0;
                    b.col = 0
                }
            }
            "previous" => b.row = b.row.saturating_sub(ROWS),
            "next" if b.row + ROWS < sheet["rowCount"].as_u64().unwrap_or_default() => {
                b.row += ROWS
            }
            "left" => b.col = b.col.saturating_sub(COLS),
            "right" if b.col + COLS < sheet["columnCount"].as_u64().unwrap_or_default() => {
                b.col += COLS
            }
            _ => {}
        }
    });
    BOOK.with_borrow_mut(|b| {
        b.pos = (b.row, b.col);
        b.extent = None
    });
    draw()
}
pub fn copy() -> Outcome<String> {
    BOOK.with_borrow(|b| {
        if b.snapshot.is_null() {
            Err("表格尚未加载".into())
        } else {
            Ok(b.snapshot.to_string())
        }
    })
}
pub async fn save() -> Outcome {
    let Some((payload, version)) = BOOK.with_borrow_mut(|b| {
        if b.busy || b.snapshot.is_null() {
            return None;
        }
        b.busy = true;
        Some((json!({"snapshot":b.snapshot,"revision":b.rev}), b.version))
    }) else {
        return Ok(());
    };
    status("保存中");
    let res = request("workbook", "PUT", payload).await;
    BOOK.with_borrow_mut(|b| {
        b.busy = false;
        status("尚未保存");
        b.rev = res?["workbook"]["revision"]
            .as_u64()
            .ok_or("表格版本无效")?;
        b.saved = version;
        if b.version == version {
            status("已保存")
        }
        Ok(())
    })
}
