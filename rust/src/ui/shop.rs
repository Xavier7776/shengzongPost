use super::{Node, block, element, label, slot, text, tree};
use crate::Reply;
use serde_json::{Value, json};

pub fn page(state: &Value) -> Reply {
    let tabs=[("frames","头像框"),("cursors","鼠标效果")].into_iter().map(|(id,title)|{
        let color=if state==id{"bg-white text-slate-900 shadow-sm"}else{"text-slate-400 hover:text-slate-600"};
        element("button",json!({"action":id,"className":format!("flex-1 text-sm font-bold py-2.5 rounded-xl transition-all {color}")}),vec![text(title)])
    }).collect();
    tree(vec![block(
        "min-h-screen bg-slate-50 pt-24 pb-12 px-4 md:px-8",
        vec![block(
            "max-w-2xl mx-auto",
            vec![
                element(
                    "route",
                    json!({"href":"/profile","className":"inline-flex items-center gap-1.5 text-xs font-bold text-slate-400 hover:text-slate-600 transition-colors mb-6"}),
                    vec![slot("back"), text("返回个人中心")],
                ),
                label("h1", "text-2xl font-black text-slate-900 mb-6", "积分商城"),
                block(
                    "space-y-6",
                    vec![
                        block("flex gap-1 p-1 bg-slate-100 rounded-2xl", tabs),
                        slot(if state == "frames" {
                            "frames"
                        } else {
                            "cursors"
                        }),
                    ],
                ),
            ],
        )],
    )])
}

fn button(state: &Value, item: &Value, owned: bool, equipped: bool) -> Node {
    let busy = &state["busy"];
    let id = &item["id"];
    let affordable = state["points"].as_i64().unwrap_or(0) >= item["price"].as_i64().unwrap_or(0);
    let (op, disabled, caption, style) = if owned && equipped {
        (
            "remove",
            !busy.is_null(),
            if busy == -1 { "..." } else { "卸下" },
            "bg-slate-100 text-slate-500 hover:bg-slate-200 transition-all active:scale-95",
        )
    } else if owned {
        (
            "equip",
            !busy.is_null(),
            if busy == id { "..." } else { "装备" },
            "bg-indigo-600 text-white hover:bg-indigo-700 transition-all active:scale-95 shadow-sm shadow-indigo-200",
        )
    } else {
        let caption = if busy == id {
            "..."
        } else if affordable {
            "购买"
        } else {
            "积分不足"
        };
        let css = if affordable {
            "transition-all active:scale-95 bg-indigo-600 text-white hover:bg-indigo-700 shadow-sm shadow-indigo-200"
        } else {
            "transition-all active:scale-95 bg-slate-100 text-slate-400 cursor-not-allowed"
        };
        ("purchase", busy == id || !affordable, caption, css)
    };
    element(
        "button",
        json!({"disabled":disabled,"action":format!("{op}:{id}"),"className":format!("text-xs font-bold px-4 py-2 rounded-xl {style}")}),
        vec![text(caption)],
    )
}

fn card(state: &Value, item: &Value) -> Node {
    let id = &item["id"];
    let frame = state["tab"] == "frames";
    let owned = state["purchased"]
        .as_array()
        .is_some_and(|p| p.contains(id));
    let equipped = state["equipped"] == *id;
    let style = if equipped {
        "border-indigo-300 bg-indigo-50/60 shadow-sm"
    } else {
        "border-slate-100 bg-white hover:border-slate-200 hover:shadow-sm"
    };
    let preview = if frame {
        "flex-shrink-0"
    } else {
        "flex-shrink-0 w-12 h-12 flex items-center justify-center"
    };
    let desc = if frame {
        "text-xs text-slate-400 mt-0.5"
    } else {
        "text-xs text-slate-400 mt-0.5 line-clamp-1"
    };
    let mut title = vec![label(
        "h3",
        "text-sm font-black text-slate-800",
        item["name"].as_str().unwrap_or_default(),
    )];
    if equipped {
        title.push(element("span",json!({"className":"text-[10px] font-bold text-indigo-600 bg-indigo-100 px-2 py-0.5 rounded-full flex items-center gap-0.5"}),vec![slot("check"),text("装备中")]))
    }
    element(
        "div",
        json!({"key":id.to_string(),"className":format!("flex items-center gap-4 p-4 rounded-2xl border transition-all {style}")}),
        vec![
            block(preview, vec![slot(&format!("preview{id}"))]),
            block(
                "flex-1 min-w-0",
                vec![
                    block("flex items-center gap-2", title),
                    label("p", desc, item["description"].as_str().unwrap_or_default()),
                    block(
                        "flex items-center gap-1.5 mt-1.5",
                        vec![
                            slot("star"),
                            label(
                                "span",
                                "text-sm font-black text-slate-700",
                                &item["price"].to_string(),
                            ),
                        ],
                    ),
                ],
            ),
            block("flex-shrink-0", vec![button(state, item, owned, equipped)]),
        ],
    )
}

pub fn products(state: &Value) -> Reply {
    if state["loading"] == true {
        return tree(vec![block(
            "flex items-center justify-center py-20",
            vec![block(
                "w-8 h-8 border-2 border-indigo-200 border-t-indigo-600 rounded-full animate-spin",
                vec![],
            )],
        )]);
    }
    let Some(rows) = state["rows"].as_array() else {
        return tree(vec![label(
            "p",
            "text-center text-slate-400 py-10",
            "加载失败",
        )]);
    };
    let mut children = vec![block(
        "bg-gradient-to-r from-amber-50 to-orange-50 rounded-2xl p-5 flex items-center justify-between border border-amber-100",
        vec![
            element(
                "div",
                json!({}),
                vec![
                    label(
                        "p",
                        "text-xs font-bold text-amber-600 uppercase tracking-wider",
                        "我的积分",
                    ),
                    label(
                        "p",
                        "text-3xl font-black text-amber-700 mt-1 tabular-nums",
                        state["balance"].as_str().unwrap_or("0"),
                    ),
                ],
            ),
            block(
                "w-14 h-14 bg-amber-100 rounded-2xl flex items-center justify-center",
                vec![slot("balance")],
            ),
        ],
    )];
    if let Some(msg) = state["msg"]["text"].as_str() {
        let css = if state["msg"]["type"] == "ok" {
            "bg-green-50 text-green-700"
        } else {
            "bg-red-50 text-red-600"
        };
        children.push(block(
            &format!("text-sm font-bold px-4 py-3 rounded-xl {css}"),
            vec![text(msg)],
        ))
    }
    for (key, name, color) in [
        ("common", "普通", "from-slate-400 to-slate-500"),
        ("rare", "稀有", "from-blue-400 to-blue-600"),
        ("epic", "史诗", "from-purple-400 to-purple-600"),
        ("legendary", "传说", "from-amber-400 to-amber-600"),
    ] {
        let cards: Vec<_> = rows
            .iter()
            .filter(|r| r["rarity"] == key)
            .map(|r| card(state, r))
            .collect();
        if cards.is_empty() {
            continue;
        }
        children.push(element("div",json!({"key":key,"className":"space-y-3"}),vec![
         block("flex items-center gap-2.5",vec![
            block(&format!("w-7 h-7 rounded-lg bg-gradient-to-br {color} flex items-center justify-center"),vec![slot(key)]),
            label("span","text-sm font-black text-slate-800",name),
            block("flex-1 h-px bg-slate-100",vec![])
         ]),
         block("space-y-2",cards)
       ]))
    }
    if state["tab"] == "cursors" {
        children.push(label(
            "p",
            "text-xs text-slate-400 text-center pt-2",
            "装备鼠标效果后，刷新页面即可看到角色跟随你的光标 🐾",
        ));
    }
    tree(vec![block("space-y-8", children)])
}

pub fn action(state: &Value) -> Reply {
    let tab = state["tab"]
        .as_str()
        .filter(|v| matches!(*v, "frames" | "cursors"))
        .ok_or("无效商品")?;
    let frames = tab == "frames";
    let field = if frames { "frameId" } else { "effectId" };
    let (verb, id) = state["action"]
        .as_str()
        .and_then(|s| s.split_once(':'))
        .ok_or("无效操作")?;
    let id = id.parse::<i64>().map_err(|_| "无效商品")?;
    let row = state["rows"]
        .as_array()
        .and_then(|r| r.iter().find(|item| item["id"] == id))
        .ok_or("无效商品")?;
    let name = row["name"].as_str().unwrap_or_default();
    let url = format!("/api/shop/{tab}");
    match verb {
        "purchase" => Ok(
            json!({"url":format!("{url}/purchase"),"body":{(field):id},"busy":id,
          "refresh":frames,"next":if frames{None}else{Some(format!("equip:{id}"))},
          "price":row["price"],"success":if frames{format!("购买成功「{name}」✨")}else{format!("购买成功「{name}」，已自动装备 ✨")},"failure":"购买失败"}),
        ),
        "equip" | "remove" => {
            let value = (verb == "equip").then_some(id);
            let success = if value.is_none() {
                "已卸下"
            } else if frames {
                "装备成功 🎉"
            } else {
                "装备成功，鼠标跟随已生效 🎉"
            };
            Ok(
                json!({"url":format!("{url}/equip"),"body":{(field):value},"busy":value.unwrap_or(-1),
             "event":if frames{"frame-equipped"}else{"cursor-equipped"},"equipped":value,"success":success,"failure":"操作失败"}),
            )
        }
        _ => Err("无效操作"),
    }
}
