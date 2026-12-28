use super::*;
const ROWS: u64 = 40;
const COLS: u64 = 26;
#[derive(Default)]
struct Book {
    snapshot: Value,
    rev: u64,
    id: String,
    row: u64,
    col: u64,
    version: u64,
    busy: bool,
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
 find("#cells").unwrap().set_inner_html(&html!{
 table{thead{tr{th{}@for c in start..end{th{(label(c))}}}}
 tbody{@for r in b.row..last{tr{th{(r+1)}
 @for c in start..end{
 @let cell=&sheet["cellData"][r.to_string()][c.to_string()];
 @let locked=["f","p","si"].iter().any(|k|!cell[*k].is_null())||cell["t"]==3||cell["t"]==4;
 @let value=match &cell["v"]{Value::Null=>cell["p"]["body"]["dataStream"].as_str().unwrap_or_default().to_owned(),Value::String(s)=>s.clone(),v=>v.to_string()};
 td{input data-r=(r) data-c=(c) aria-label=(format!("{}{}",label(c),r+1)) readonly[locked] value=(value);}
 }
 }}}
 }
 }.into_string());
 })
}
pub fn switch(a: &str, e: &Element) {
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
    draw()
}
pub fn edit(e: Event) {
    let Some(el) = target(&e).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) else {
        return;
    };
    if el.read_only() {
        return;
    }
    let (Some(r), Some(c)) = (el.get_attribute("data-r"), el.get_attribute("data-c")) else {
        return;
    };
    BOOK.with_borrow_mut(|b| {
        let grid = &mut b.snapshot["sheets"][&b.id]["cellData"];
        if !(grid.is_null() || grid.is_object()) || !(grid[&r].is_null() || grid[&r].is_object()) {
            return error("不支持当前单元格格式");
        }
        let cell = &mut grid[r][c];
        if cell.is_null() {
            *cell = json!({})
        }
        if !cell.is_object() {
            return error("不支持当前单元格格式");
        }
        let val = el.value();
        if val.is_empty() {
            let obj = cell.as_object_mut().unwrap();
            obj.remove("v");
            obj.remove("t");
        } else if let Ok(n) = val.parse::<serde_json::Number>()
            && n.to_string() == val
            && val.len() < 16
        {
            cell["v"] = n.into();
            cell["t"] = 2.into()
        } else {
            cell["v"] = val.into();
            cell["t"] = 1.into()
        }
        b.version += 1;
        status("尚未保存")
    })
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
        if b.version == version {
            status("已保存")
        }
        Ok(())
    })
}
