use super::*;
type Pos = (u64, u64);
fn value(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}
pub(super) fn display(cell: &Value) -> String {
    if cell["t"] == 3 {
        return if cell["v"] == 1 || cell["v"] == true {
            "TRUE"
        } else {
            "FALSE"
        }
        .into();
    }
    if !cell["p"].is_null() {
        return value(&cell["p"]["body"]["dataStream"]);
    }
    if cell["v"].is_null() {
        return value(&cell["f"]);
    }
    value(&cell["v"])
}
pub(super) fn locked(cell: &Value) -> bool {
    !cell.is_null()
        && (!cell.is_object()
            || !cell["p"].is_null()
            || !cell["si"].is_null()
            || cell["t"] == 3 && cell["f"].is_null()
            || cell["t"] == 4 && cell["f"].is_null())
}
fn at(b: &Book, (r, c): Pos) -> &Value {
    &b.snapshot["sheets"][&b.id]["cellData"][r.to_string()][c.to_string()]
}
fn spill(b: &Book, p: Pos) -> Option<&String> {
    b.spills.get(&b.id)?.get(&p)
}
fn sheet(b: &mut Book) -> &mut Value {
    &mut b.snapshot["sheets"][&b.id]
}
fn style_data<'a>(book: &'a Value, cell: &'a Value) -> &'a Value {
    if let Some(k) = cell["s"].as_str() {
        &book["styles"][k]
    } else {
        &cell["s"]
    }
}
pub(super) fn style(book: &Value, cell: &Value) -> String {
    let s = style_data(book, cell);
    let mut css = String::new();
    if s["bl"] == 1 {
        css.push_str("font-weight:700;")
    }
    if s["it"] == 1 {
        css.push_str("font-style:italic;")
    }
    if s["ht"] == 2 {
        css.push_str("text-align:center;")
    } else if cell["t"] == 2 {
        css.push_str("text-align:right;")
    }
    css
}
pub(super) fn bar(b: &Book) {
    let (r, c) = b.pos;
    caption("#address", &format!("{}{}", label(c), r + 1));
    if let Some(i) = input("#formula") {
        let cell = at(b, b.pos);
        if let Some(s) = spill(b, b.pos) {
            i.set_read_only(true);
            i.set_value(s);
            return;
        }
        i.set_read_only(locked(cell));
        i.set_value(
            &cell["f"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| display(cell)),
        )
    }
}
pub(super) fn remember(b: &mut Book) {
    if b.undo.len() >= 20 {
        b.undo.remove(0);
    }
    b.undo.push((b.snapshot.clone(), b.id.clone()));
    b.redo.clear();
    b.pending = false
}
pub(super) fn mark(b: &mut Book) {
    b.version += 1;
    status("尚未保存")
}
fn set(b: &mut Book, (r, c): Pos, s: &str) -> bool {
    if spill(b, (r, c)).is_some() {
        return false;
    }
    let grid = &mut sheet(b)["cellData"];
    let (r, c) = (r.to_string(), c.to_string());
    if !(grid.is_null() || grid.is_object())
        || !(grid[&r].is_null() || grid[&r].is_object())
        || locked(&grid[&r][&c])
    {
        return false;
    }
    let cell = &mut grid[r][c];
    if cell.is_null() {
        *cell = json!({})
    }
    let obj = cell.as_object_mut().unwrap();
    for k in ["f", "v", "t"] {
        obj.remove(k);
    }
    if s.starts_with('=') {
        cell["f"] = json!(s)
    } else if let Ok(n) = s.parse::<serde_json::Number>()
        && n.to_string() == s
        && s.len() < 16
    {
        cell["v"] = n.into();
        cell["t"] = json!(2)
    } else if !s.is_empty() {
        cell["v"] = json!(s);
        cell["t"] = json!(1)
    }
    true
}
pub(super) fn recalc(_b: &mut Book) {
    #[cfg(feature = "spreadsheet")]
    match formula::calculate(&mut _b.snapshot, None) {
        Ok(spills) => _b.spills = spills,
        Err(e) => {
            _b.spills.clear();
            error(&format!("重新计算失败，{e}"))
        }
    }
}
fn target_pos(e: &Event) -> Option<Pos> {
    let t = target(e)?;
    Some((
        t.get_attribute("data-r")?.parse().ok()?,
        t.get_attribute("data-c")?.parse().ok()?,
    ))
}
fn select(e: Event) {
    let Some(pos) = target_pos(&e) else { return };
    BOOK.with_borrow_mut(|b| {
        b.pos = pos;
        b.extent = None;
        merge::highlight(b);
        b.pending = false;
        bar(b);
        if let Some(s) = at(b, pos)["f"].as_str()
            && let Some(i) = target(&e).and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        {
            i.set_value(s)
        }
    })
}
fn edit(e: Event) {
    let Some(i) = target(&e).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
        return;
    };
    if i.read_only() {
        return;
    }
    BOOK.with_borrow_mut(|b| {
        if b.snapshot.is_null() {
            return;
        }
        if !b.pending {
            remember(b);
            b.pending = true
        }
        let pos = target_pos(&e).unwrap_or(b.pos);
        if !set(b, pos, &i.value()) {
            return error("无法编辑该单元格");
        }
        if i.id() == "formula" {
            if let Some(t) = input(&format!(
                "#cells input[data-r='{}'][data-c='{}']",
                pos.0, pos.1
            )) {
                t.set_value(&i.value())
            }
        } else if let Some(t) = input("#formula") {
            t.set_value(&i.value())
        }
        mark(b)
    })
}
fn finish(e: Event) {
    BOOK.with_borrow_mut(|b| {
        if b.snapshot.is_null() {
            return;
        }
        if b.pending {
            recalc(b);
            b.pending = false;
            for i in elements("#cells input") {
                if let Ok(i) = i.dyn_into::<HtmlInputElement>()
                    && let (Some(r), Some(c)) =
                        (i.get_attribute("data-r"), i.get_attribute("data-c"))
                {
                    let v = &b.snapshot["sheets"][&b.id]["cellData"][&r][&c];
                    if let (Ok(r), Ok(c)) = (r.parse(), c.parse()) {
                        let s = spill(b, (r, c));
                        i.set_read_only(s.is_some() || locked(v));
                        i.set_value(&s.cloned().unwrap_or_else(|| display(v)));
                    }
                }
            }
        }
        if let Some(pos) = target_pos(&e)
            && let Some(i) = target(&e).and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        {
            i.set_value(
                &spill(b, pos)
                    .cloned()
                    .unwrap_or_else(|| display(at(b, pos))),
            )
        }
    })
}
fn paste(e: Event) {
    let Some((r, c)) = target_pos(&e) else { return };
    let Some(raw) = e
        .dyn_ref::<web_sys::ClipboardEvent>()
        .and_then(|x| x.clipboard_data())
        .and_then(|x| x.get_data("text/plain").ok())
    else {
        return;
    };
    if !raw.contains(['\t', '\n']) {
        return;
    }
    e.prevent_default();
    let values: Vec<_> = raw
        .lines()
        .enumerate()
        .flat_map(|(i, line)| {
            line.split('\t')
                .enumerate()
                .map(move |(j, s)| ((r + i as u64, c + j as u64), s))
        })
        .take(10001)
        .collect();
    if values.len() > 10000 {
        return error("一次最多粘贴一万个单元格");
    }
    BOOK.with_borrow_mut(|b| {
        let max = values
            .iter()
            .fold((r, c), |(a, b), (p, _)| (a.max(p.0), b.max(p.1)));
        let rect = merge::Rect::new((r, c), max);
        if merge::ranges(&b.snapshot["sheets"][&b.id]).any(|m| m.intersects(rect)) {
            return error("粘贴范围包含合并单元格，请先取消合并");
        }
        if values.iter().any(|(p, _)| {
            p.0 >= 1000000 || p.1 >= 16384 || spill(b, *p).is_some() || locked(at(b, *p))
        }) {
            return error("粘贴范围超出限制或包含只读单元格");
        }
        remember(b);
        for (pos, s) in values {
            if !set(b, pos, s) {
                if let Some((v, _)) = b.undo.pop() {
                    b.snapshot = v
                }
                return error("当前表格不支持批量编辑");
            }
            let w = sheet(b);
            for (k, n) in [("rowCount", pos.0 + 1), ("columnCount", pos.1 + 1)] {
                if w[k].as_u64().unwrap_or_default() < n {
                    w[k] = json!(n)
                }
            }
        }
        mark(b);
        recalc(b)
    });
    draw()
}
pub(super) fn command(a: &str) -> bool {
    if !matches!(
        a,
        "undo"
            | "merge"
            | "unmerge"
            | "redo"
            | "addrow"
            | "addcol"
            | "bold"
            | "italic"
            | "center"
            | "addsheet"
            | "rename"
    ) {
        return false;
    }
    BOOK.with_borrow_mut(|b| {
        if b.snapshot.is_null() {
            return;
        }
        if a == "merge" || a == "unmerge" {
            return merge::change(b, a == "unmerge");
        }
        b.extent = None;
        if a == "undo" || a == "redo" {
            let state = if a == "undo" {
                b.undo.pop()
            } else {
                b.redo.pop()
            };
            if let Some((snap, id)) = state {
                let back = (
                    std::mem::replace(&mut b.snapshot, snap),
                    std::mem::replace(&mut b.id, id),
                );
                if a == "undo" {
                    b.redo.push(back)
                } else {
                    b.undo.push(back)
                }
                b.pending = false;
                b.pos = (0, 0);
                b.row = 0;
                b.col = 0;
                recalc(b);
                mark(b)
            }
            return;
        }
        if a == "addsheet" || a == "rename" {
            let count = b.snapshot["sheetOrder"].as_array().map_or(0, Vec::len);
            if a == "addsheet" && count >= 100 {
                return error("最多 100 个工作表");
            }
            let default = if a == "rename" {
                value(&sheet(b)["name"])
            } else {
                format!("工作表{}", count + 1)
            };
            let Ok(Some(name)) = win().prompt_with_message_and_default("工作表名称", &default)
            else {
                return;
            };
            let name = name.trim();
            if name.is_empty()
                || name.chars().count() > 31
                || name.contains(['[', ']', ':', '*', '?', '/', '\\'])
                || b.snapshot["sheets"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .any(|(k, v)| v["name"] == name && (a == "addsheet" || *k != b.id))
            {
                return error("请输入有效且不重复的工作表名称");
            }
            remember(b);
            if a == "rename" {
                #[cfg(feature = "spreadsheet")]
                if let Err(e) = formula::calculate(&mut b.snapshot, Some((&b.id, name))) {
                    if let Some((snap, _)) = b.undo.pop() {
                        b.snapshot = snap
                    }
                    return error(&e);
                }
                sheet(b)["name"] = json!(name);
                recalc(b)
            } else {
                let id = format!("sheet-{}", js_sys::Date::now());
                b.snapshot["sheetOrder"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(id));
                b.snapshot["sheets"][&id] =
                    json!({"id":id,"name":name,"rowCount":100,"columnCount":26,"cellData":{}});
                b.id = id;
                b.pos = (0, 0);
                b.row = 0;
                b.col = 0
            }
        } else if a == "addrow" || a == "addcol" {
            let (k, limit) = if a == "addrow" {
                ("rowCount", 1000000)
            } else {
                ("columnCount", 16384)
            };
            let n = sheet(b)[k].as_u64().unwrap_or_default();
            if n >= limit {
                return error("已达到表格大小上限");
            }
            remember(b);
            sheet(b)[k] = json!(n + 1);
            if a == "addrow" {
                b.row = n / ROWS * ROWS
            } else {
                b.col = n / COLS * COLS
            }
        } else {
            let cell = at(b, b.pos);
            if locked(cell) {
                return error("该单元格为只读");
            }
            let mut s = style_data(&b.snapshot, cell).clone();
            if !s.is_object() {
                s = json!({})
            }
            let (k, n) = match a {
                "bold" => ("bl", 1),
                "italic" => ("it", 1),
                _ => ("ht", 2),
            };
            s[k] = json!(if s[k] == n { 0 } else { n });
            remember(b);
            let (r, c) = b.pos;
            sheet(b)["cellData"][r.to_string()][c.to_string()]["s"] = s;
        }
        mark(b)
    });
    draw();
    true
}
fn keyboard(e: Event) {
    let Some(k) = e.dyn_ref::<KeyboardEvent>() else {
        return;
    };
    let key = k.key();
    if k.ctrl_key() || k.meta_key() {
        match key.to_lowercase().as_str() {
            "s" => {
                k.prevent_default();
                BOOK.with_borrow_mut(recalc);
                task(save())
            }
            "z" | "y" => {
                k.prevent_default();
                command(if key == "y" || k.shift_key() {
                    "redo"
                } else {
                    "undo"
                });
            }
            _ => {}
        }
        return;
    }
    if k.is_composing() {
        return;
    }
    let (r, c) = BOOK.with_borrow(|b| b.pos);
    if k.shift_key() && key.starts_with("Arrow") {
        k.prevent_default();
        BOOK.with_borrow_mut(|b| {
            let (y, x) = b.extent.unwrap_or(b.pos);
            let sheet = &b.snapshot["sheets"][&b.id];
            let max_y = sheet["rowCount"]
                .as_u64()
                .unwrap_or(1)
                .saturating_sub(1)
                .min(b.row + ROWS - 1);
            let max_x = sheet["columnCount"]
                .as_u64()
                .unwrap_or(1)
                .saturating_sub(1)
                .min(b.col + COLS - 1);
            b.extent = Some(match key.as_str() {
                "ArrowDown" => ((y + 1).min(max_y), x),
                "ArrowUp" => (y.saturating_sub(1).max(b.row), x),
                "ArrowLeft" => (y, x.saturating_sub(1).max(b.col)),
                _ => (y, (x + 1).min(max_x)),
            });
            merge::highlight(b)
        });
        return;
    }
    let next = match key.as_str() {
        "Enter" | "ArrowDown" => (r + 1, c),
        "ArrowUp" => (r.saturating_sub(1), c),
        _ => return,
    };
    let next = BOOK.with_borrow(|b| {
        let sheet = &b.snapshot["sheets"][&b.id];
        let dest = if next.0 > r {
            merge::ranges(sheet)
                .find(|a| a.contains((r, c)))
                .map(|a| (a.last().0 + 1, c))
                .unwrap_or(next)
        } else {
            next
        };
        merge::ranges(sheet)
            .find(|a| a.contains(dest))
            .map(|a| a.first())
            .unwrap_or(dest)
    });
    if let Some(i) = input(&format!(
        "#cells input[data-r='{}'][data-c='{}']",
        next.0, next.1
    )) {
        k.prevent_default();
        let _ = i.focus();
    }
}
pub fn init() -> Outcome {
    let cells = find("#cells").unwrap();
    merge::init(&cells)?;
    listen(&cells, "focusin", select)?;
    listen(&cells, "paste", paste)?;
    for t in [cells, find("#formula").unwrap()] {
        listen(&t, "input", edit)?;
        listen(&t, "focusout", finish)?;
        listen(&t, "keydown", keyboard)?;
    }
    listen(&win(), "beforeunload", |e| {
        if BOOK.with_borrow(|b| b.version != b.saved) {
            e.prevent_default()
        }
    })
}
